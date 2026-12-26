#!/usr/bin/env bash
# Acceptance boot tests. Usage: test-qemu.sh [restart|soak]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

MODE="${1:-restart}"
case $MODE in
    restart) DURATION=60; ARGS=(--test-restart) ;;
    soak)    DURATION=600; ARGS=() ;;
    *) echo "usage: $0 [restart|soak]"; exit 2 ;;
esac
LOG="dist/qemu-$MODE.log"

fail() { echo "[FAIL] $1"; tail -n 60 "$LOG"; exit 1; }
count() { grep -Fc -- "$1" "$LOG" || true; }

echo "[TEST] $MODE: running QEMU for ${DURATION}s"
STATUS=0
timeout "$DURATION" scripts/qemu.sh "${ARGS[@]}" </dev/null >"$LOG" 2>&1 || STATUS=$?

# RustDroid runs until killed, so only a timeout is a pass.
((STATUS == 124)) || fail "QEMU exited early with status $STATUS"
(($(count "Kernel panic") == 0)) || fail "kernel panic"
(($(count "[ERROR]") == 0)) || fail "init reported an error"
(($(count "[BOOT] Filesystem initialized") == 1)) || fail "filesystems not mounted"
(($(count "[READY] RustDroid is operational") == 1)) || fail "never became ready"

STARTS=$(count "[SERVICE] RustDroid system service started")
if [[ $MODE == restart ]]; then
    ((STARTS >= 2)) || fail "service was not restarted"
else
    ((STARTS == 1)) || fail "service started $STARTS times, expected 1"
    (($(count "Heartbeat #") >= 100)) || fail "heartbeats stopped"
fi
echo "[PASS] $MODE (service starts: $STARTS)"
