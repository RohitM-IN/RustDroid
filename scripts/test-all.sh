#!/usr/bin/env bash
# Everything: the host checks, a build, then the boot tests side by side.
# Usage: test-all.sh [boots at a time, 5 unless said]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

SECONDS=0
scripts/test-host.sh
echo "[TIME] host checks done after ${SECONDS}s"
scripts/build.sh
echo "[TIME] built after ${SECONDS}s"

BOOTS=(hardware-look hardware-permissions hardware-apps hardware-system hardware-background
    sdk browser music touch restart persist audio shutdown)
STATUS=0
mkdir -p dist
printf '%s\n' "${BOOTS[@]}" | xargs -P "${1:-5}" -I{} bash -c '
    started=$SECONDS
    if scripts/test-qemu.sh "$1" >"dist/test-$1.out" 2>&1; then result=PASS; else result=FAIL; fi
    echo "[$result] $1 in $((SECONDS - started))s"
    [[ $result == PASS ]] || { tail -n 20 "dist/test-$1.out"; exit 1; }
' _ {} || STATUS=$?
echo "[TIME] finished after ${SECONDS}s"
exit "$STATUS"
