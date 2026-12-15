#!/bin/bash
# Ubuntu cleanup script for the July app

. "$(dirname "$0")/cleanup_guard.sh"

echo "Cleaning existing July installations..."

# Stop July (regular and nightly). Exact names, so nothing else is matched.
pkill -x July || true
pkill -x July-nightly || true
pkill -f jan-llama-worker || true  # -x would miss it on Linux, which truncates names to 15 characters

# Remove July's data folders (regular and nightly)
rm -rf ~/.local/share/July ~/.local/share/July-nightly
rm -rf ~/.local/share/io.github.julyhq.July ~/.local/share/io.github.julyhq.July.nightly
rm -rf ~/.config/io.github.julyhq.July ~/.config/io.github.julyhq.July.nightly
rm -rf ~/.cache/io.github.julyhq.July ~/.cache/io.github.julyhq.July.nightly

echo "July cleanup completed"
