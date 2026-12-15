# Sourced by the cleanup scripts. They delete July's app and every July data
# folder, so they run only on a CI runner, or when AUTOQA_ALLOW_CLEANUP=1 says
# this machine's July data may go.
if [ "${GITHUB_ACTIONS:-}" != "true" ] && [ "${AUTOQA_ALLOW_CLEANUP:-}" != "1" ]; then
    echo "Refusing to clean up: this deletes July and all its data." >&2
    echo "Set AUTOQA_ALLOW_CLEANUP=1 to allow it outside CI." >&2
    exit 1
fi
