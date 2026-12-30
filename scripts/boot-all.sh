#!/usr/bin/env bash
# Runs the named boot tests side by side. Usage: boot-all.sh TEST...
# RD_JOBS machines at a time, 5 unless said.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
mkdir -p dist
printf '%s\n' "$@" | xargs -P "${RD_JOBS:-5}" -I{} bash -c '
    started=$SECONDS
    if scripts/test-qemu.sh "$1" >"dist/test-$1.out" 2>&1; then result=PASS; else result=FAIL; fi
    echo "[$result] $1 in $((SECONDS - started))s"
    [[ $result == PASS ]] || { tail -n 20 "dist/test-$1.out"; exit 1; }
' _ {}
