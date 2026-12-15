# Releasing July

The rules are in [GOVERNANCE.md](GOVERNANCE.md#releases). This file is the checklist.

1. **Bump the version** in a pull request: `src-tauri/Cargo.toml`, `src-tauri/jan-cli/Cargo.toml` and `src-tauri/tauri.conf.json` must agree (`bash .github/scripts/stamp-version.sh --check`). Update both `Cargo.lock` files. Rename `## Unreleased` in `CHANGES.md` to `## X.Y.Z`; its text becomes the release notes.
2. **Build the draft:** run *Release (draft)* (`release.yml`) on `master` with the version. It builds macOS, Windows and Linux unsigned, and attaches them with `SHA256SUMS` to a draft release. Nothing is published and no tag exists yet.
3. **Sign (macOS and Windows):** a signer downloads the builds from the draft, signs them on their own machine (on macOS, also notarizes and staples them), replaces them in the draft, updates `SHA256SUMS`, and adds a row to `SIGNERS.md`. Without a signer, the builds stay unsigned and the notes say so.
4. **Updater bundles:** run *Release updater bundles* (`release-updater.yml`) on `master`, with the version and the platforms to offer: `linux`, plus `macos` and `windows` only once they are signed. The job checks the platform signatures, signs the update bundles with the updater key, and attaches them with `latest.json`.
5. **Check and publish:** a second maintainer checks every file against `SHA256SUMS` and the signatures, then publishes the draft. Publishing creates the tag `vX.Y.Z` at the commit that was built. Release immutability is on: a published release can't be changed.

## Notes

- **Pre-releases and the updater:** the app's update feed is `releases/latest/download/latest.json`. GitHub's "latest" skips pre-releases, so a pre-release is never offered as an update. Installs pick up updates from the first full release on.
- **Apple Silicon only:** the macOS build is for Apple Silicon. The llama.cpp worker, `mlx-server`, `bun` and `uv` have no Intel builds, so an Intel slice would open July without local models or tools. The build job fails if anything in the app has no arm64 slice, and `latest.json` lists only `darwin-aarch64`.
