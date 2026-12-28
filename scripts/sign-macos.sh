#!/bin/bash
# Sign, notarize and staple the macOS build of a draft release, on a signer's
# own Mac. RELEASING.md has the steps around it.
#
#   SIGN_IDENTITY=<certificate name or SHA-1> NOTARY_PROFILE=<profile> \
#     scripts/sign-macos.sh <folder with the draft's files> <new output folder>
#
# SIGN_IDENTITY   a "Developer ID Application" certificate in your Keychain
#                 (`security find-identity -v -p codesigning` lists them)
# NOTARY_PROFILE  a profile saved with `xcrun notarytool store-credentials`
#
# The output folder gets the signed dmg, under the same name, and a SHA256SUMS
# with the dmg's line replaced. Nothing is uploaded except to Apple's notary.
set -euo pipefail

die() { echo "error: $*" >&2; exit 1; }

[ $# -eq 2 ] || die "usage: $0 <folder with the draft's files> <new output folder>"
: "${SIGN_IDENTITY:?set it to your Developer ID Application certificate}"
: "${NOTARY_PROFILE:?set it to your notarytool Keychain profile}"
entitlements="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/Entitlements.plist"

in=$(cd "$1" && pwd)
[ ! -e "$2" ] || die "$2 already exists"
dmgs=("$in"/*.dmg)
{ [ ${#dmgs[@]} -eq 1 ] && [ -f "${dmgs[0]}" ]; } || die "expected exactly one dmg in $in"
dmg=${dmgs[0]}
name=$(basename "$dmg")

# Only sign the file CI built.
line=$(awk -v f="$name" '$2 == f' "$in/SHA256SUMS")
[ -n "$line" ] || die "$name is not in SHA256SUMS"
(cd "$in" && shasum -a 256 -c - <<<"$line") || die "$name does not match SHA256SUMS"

mkdir -p "$2"
out=$(cd "$2" && pwd)
work=$(mktemp -d)
mnt="$work/mnt"
mkdir "$mnt"
cleanup() {
  hdiutil detach "$mnt" -quiet 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

sign() { codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$@"; }

# Submits a file and waits. notarytool exits 0 even when Apple rejects it.
notarize() {
  local result="$work/result.json" id
  xcrun notarytool submit "$1" --keychain-profile "$NOTARY_PROFILE" --wait --output-format json >"$result"
  id=$(plutil -extract id raw "$result")
  if [ "$(plutil -extract status raw "$result")" != Accepted ]; then
    xcrun notarytool log "$id" --keychain-profile "$NOTARY_PROFILE" >&2 || true
    die "Apple did not accept $(basename "$1") (submission $id)"
  fi
  echo "notarized $(basename "$1") (submission $id)"
}

app="$work/July.app"
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$mnt" >/dev/null
ditto --noextattr "$mnt/July.app" "$app"
hdiutil detach "$mnt" -quiet

# Inside out: a bundle's signature covers what is in it.
main="$app/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$app/Contents/Info.plist")"
while IFS= read -r -d '' f; do
  case "$(file -b "$f")" in *Mach-O*) ;; *) continue ;; esac
  case "$f" in
    "$main") ;; # signed with the app, below
    */MacOS/bun | */MacOS/uv)
      # These keep their makers' signatures. Signing them again would drop the
      # entitlements bun needs to run JavaScript.
      codesign --verify --strict "$f" || die "$(basename "$f") has no valid signature"
      info=$(codesign -dv "$f" 2>&1)
      if [[ $info != *"flags="*"runtime"* || $info == *"TeamIdentifier=not set"* ]]; then
        die "$(basename "$f") is not signed by its maker for notarization"
      fi
      echo "kept      $(basename "$f") ($(sed -n 's/^TeamIdentifier=//p' <<<"$info"))"
      ;;
    *)
      sign "$f" 2>/dev/null || die "could not sign $f"
      echo "signed    $(basename "$f")"
      ;;
  esac
done < <(find "$app" -type f -print0)
while IFS= read -r -d '' b; do
  sign "$b" 2>/dev/null || die "could not sign $b"
  echo "signed    $(basename "$b")"
done < <(find "$app/Contents/Resources" -name '*.bundle' -print0)
sign --entitlements "$entitlements" "$app" 2>/dev/null || die "could not sign July.app"
codesign --verify --deep --strict "$app"
echo "signed    July.app"

ditto -c -k --keepParent "$app" "$work/July.zip"
notarize "$work/July.zip"
xcrun stapler staple -q "$app"

# Put the signed app into CI's own disk image, so its layout stays.
rw="$work/rw.dmg"
hdiutil convert "$dmg" -format UDRW -o "$rw" -quiet
hdiutil resize -size "$(($(du -sm "$app" | cut -f1) + 100))m" "$rw"
hdiutil attach "$rw" -nobrowse -mountpoint "$mnt" >/dev/null
rm -rf "$mnt/July.app"
ditto "$app" "$mnt/July.app"
hdiutil detach "$mnt" -quiet
hdiutil convert "$rw" -format UDZO -imagekey zlib-level=9 -o "$out/$name" -quiet
codesign --force --timestamp --sign "$SIGN_IDENTITY" "$out/$name" 2>/dev/null
notarize "$out/$name"
xcrun stapler staple -q "$out/$name"

# The checks release-updater.yml makes, on the finished file.
hdiutil attach "$out/$name" -nobrowse -readonly -mountpoint "$mnt" >/dev/null
codesign --verify --deep --strict "$mnt/July.app"
spctl --assess --type execute -vv "$mnt/July.app"
hdiutil detach "$mnt" -quiet
spctl --assess --type open --context context:primary-signature "$out/$name"

sum=$(shasum -a 256 "$out/$name" | cut -d' ' -f1)
awk -v f="$name" -v s="$sum" '$2 == f { print s "  " f; next } { print }' "$in/SHA256SUMS" >"$out/SHA256SUMS"
cat "$out/SHA256SUMS"
