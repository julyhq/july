#!/bin/bash
# macOS post-test cleanup script for the July app

. "$(dirname "$0")/cleanup_guard.sh"

echo "Cleaning up after tests..."

# Stop July (regular and nightly). Exact names, so nothing else is matched.
pkill -x July || true
pkill -x July-nightly || true
pkill -x jan-llama-worker || true

# Remove the app
rm -rf /Applications/July.app /Applications/July-nightly.app
rm -rf ~/Applications/July.app ~/Applications/July-nightly.app

# Remove July's data folders (regular and nightly)
rm -rf ~/Library/Application\ Support/July
rm -rf ~/Library/Application\ Support/July-nightly
rm -rf ~/Library/Application\ Support/io.github.julyhq.July
rm -rf ~/Library/Application\ Support/io.github.julyhq.July.nightly
rm -rf ~/Library/Caches/io.github.julyhq.July
rm -rf ~/Library/Caches/io.github.julyhq.July.nightly
rm -rf ~/Library/WebKit/io.github.julyhq.July
rm -rf ~/Library/WebKit/io.github.julyhq.July.nightly
rm -rf ~/Library/Preferences/io.github.julyhq.July.plist
rm -rf ~/Library/Preferences/io.github.julyhq.July.nightly.plist
rm -rf ~/Library/Saved\ Application\ State/io.github.julyhq.July.savedState
rm -rf ~/Library/Saved\ Application\ State/io.github.julyhq.July.nightly.savedState

# Clean up the downloaded installer
rm -f "/tmp/july-installer.dmg"
rm -rf "/tmp/july-mount"

echo "Cleanup completed"
