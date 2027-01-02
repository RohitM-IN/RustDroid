#!/usr/bin/env bash
# Everything: the host checks, a build, then the boot tests side by side.
# For merging into main; while working, test-changed.sh runs only what was touched.
# Usage: test-all.sh, with RD_JOBS machines at a time, 5 unless said.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

SECONDS=0
scripts/test-host.sh
echo "[TIME] host checks done after ${SECONDS}s"
scripts/build.sh
echo "[TIME] built after ${SECONDS}s"

BOOTS=(hardware-look hardware-permissions hardware-apps hardware-system hardware-background
    sdk gallery download bridge recents reset browser music touch lock wifi time restart persist audio shutdown)
STATUS=0
scripts/boot-all.sh "${BOOTS[@]}" || STATUS=$?
echo "[TIME] finished after ${SECONDS}s"
exit "$STATUS"
