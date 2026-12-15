#!/usr/bin/env bash
# Convenience launcher for the locally-built July agent binary.
# Usage:
#   ./july-agent.sh                 -> opens the interactive agent UI
#   ./july-agent.sh agent status    -> forwards any args straight to `july`
#   ./july-agent.sh agent run "..." -> run a task headlessly

set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
JAN_BIN="$DIR/src-tauri/resources/bin/july"

if [ ! -x "$JAN_BIN" ]; then
  echo "error: july binary not found or not executable at $JAN_BIN" >&2
  exit 1
fi

cd "$DIR/src-tauri"

if [ "$#" -eq 0 ]; then
  exec "$JAN_BIN" agent ui
else
  exec "$JAN_BIN" "$@"
fi
