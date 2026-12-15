#!/bin/bash
# Ubuntu post-test cleanup script

IS_NIGHTLY="$1"

. "$(dirname "$0")/cleanup_guard.sh"

echo "Cleaning up after tests..."

# Stop July (regular and nightly). Exact names, so nothing else is matched.
pkill -x July || true
pkill -x July-nightly || true
pkill -f jan-llama-worker || true  # -x would miss it on Linux, which truncates names to 15 characters

# Remove July's data folders (regular and nightly)
rm -rf ~/.local/share/July ~/.local/share/July-nightly
rm -rf ~/.local/share/io.github.julyhq.July ~/.local/share/io.github.julyhq.July.nightly
rm -rf ~/.config/io.github.julyhq.July ~/.config/io.github.julyhq.July.nightly
rm -rf ~/.cache/io.github.julyhq.July ~/.cache/io.github.julyhq.July.nightly

# Uninstall the package
if [ "$IS_NIGHTLY" = "true" ]; then
    PACKAGE_NAME="july-nightly"
else
    PACKAGE_NAME="july"
fi

echo "Attempting to uninstall package: $PACKAGE_NAME"

if dpkg -s "$PACKAGE_NAME" >/dev/null 2>&1; then
    echo "Found package $PACKAGE_NAME, uninstalling..."
    sudo dpkg -r "$PACKAGE_NAME" || true
    sudo apt-get autoremove -y || true
else
    echo "Package $PACKAGE_NAME is not installed"
fi

# Clean up the downloaded installer
rm -f "/tmp/july-installer.deb"

echo "Cleanup completed"
