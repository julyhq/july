#!/usr/bin/env bash
# Builds the `july` agent CLI from this checkout and installs it, on Linux and
# macOS. Windows has install-july-agent.ps1; this script also works from Git
# Bash.
#
# July publishes no CLI builds yet, so building from source is the only way to
# install it. Builds from source have no update channel embedded, so
# `july update` does nothing.
set -euo pipefail

INSTALL_DIR="${JAN_INSTALL_DIR:-$HOME/.local/bin}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

usage() {
  cat <<'EOF'
Usage: scripts/install-july-agent.sh [options]

  --dir DIR         Install directory (default: $JAN_INSTALL_DIR or ~/.local/bin)
  --source          Accepted for compatibility; building from source is the only mode
  -h, --help        Show this help

Examples:
  scripts/install-july-agent.sh                      # build and install to ~/.local/bin
  scripts/install-july-agent.sh --dir /usr/local/bin # needs write access to that dir
EOF
}

die() {
  echo "error: $*" >&2
  exit 1
}

while [ $# -gt 0 ]; do
  case "$1" in
    --dir) INSTALL_DIR="${2:?--dir needs a path}"; shift 2 ;;
    --source) shift ;;
    --channel|--version) die "$1 is not supported: July publishes no CLI builds, so this script builds from source" ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown option: $1" ;;
  esac
done

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) BINARY_NAME="july.exe" ;;
  *) BINARY_NAME="july" ;;
esac

install_binary() {
  local src="$1" dest="$INSTALL_DIR/$BINARY_NAME"
  mkdir -p "$INSTALL_DIR" || die "cannot create $INSTALL_DIR"
  [ -w "$INSTALL_DIR" ] || die "$INSTALL_DIR is not writable; pick another --dir or fix permissions"
  # Replacing a running binary fails on some systems; remove it first.
  rm -f "$dest"
  install -m 755 "$src" "$dest"
  echo "installed $dest"
  case ":$PATH:" in
    *":$INSTALL_DIR:"*) ;;
    *) echo "note: $INSTALL_DIR is not on your PATH; add it to your shell profile" ;;
  esac
}

command -v cargo >/dev/null 2>&1 || die "cargo not found; install Rust first"
echo "building the CLI from $REPO_ROOT (release)"
# The CLI and the desktop app are mutually exclusive feature configs, so the
# default features must stay off.
(cd "$REPO_ROOT/src-tauri/jan-cli" && cargo build --no-default-features --features cli --release)
built="$REPO_ROOT/src-tauri/target/release/$BINARY_NAME"
[ -f "$built" ] || die "expected a binary at $built"
install_binary "$built"
