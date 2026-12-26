#!/usr/bin/env bash
# Acceptance boot tests. Usage: test-qemu.sh [restart|shutdown|soak]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

MODE="${1:-restart}"
EXPECTED=124 # RustDroid runs until killed, so a timeout is the pass.
case $MODE in
    restart)  DURATION=60;  ARGS=(--test restart) ;;
    shutdown) DURATION=90;  ARGS=(--test shutdown); EXPECTED=0 ;;
    soak)     DURATION=600; ARGS=() ;;
    *) echo "usage: $0 [restart|shutdown|soak]"; exit 2 ;;
esac
LOG="dist/qemu-$MODE.log"

fail() { echo "[FAIL] $1"; tail -n 60 "$LOG"; exit 1; }
count() { grep -Fc -- "$1" "$LOG" || true; }
starts() { count "[SUPERVISOR] Started $1 "; }

echo "[TEST] $MODE: running QEMU for up to ${DURATION}s"
STATUS=0
timeout "$DURATION" scripts/qemu.sh "${ARGS[@]}" </dev/null >"$LOG" 2>&1 || STATUS=$?

((STATUS == EXPECTED)) || fail "QEMU exit status $STATUS, expected $EXPECTED"
(($(count "Kernel panic") == 0)) || fail "kernel panic"
(($(count "[ERROR]") == 0)) || fail "init reported an error"
(($(count "[BOOT] Filesystem initialized") == 1)) || fail "filesystems not mounted"
(($(count "[READY] RustDroid is operational") == 1)) || fail "never became ready"
(($(count "[PROBE] ok #1:") >= 1)) || fail "services could not call each other"
(($(count "hello, probe; os=RustDroid; events=1") >= 1)) || fail "unexpected replies"
(($(count "[LOG] Info") >= 1)) || fail "nothing reached the log service"

SERVICES=(rd-servicemanager rd-logd rd-configd rd-eventd rd-hello-service rd-probe)
case $MODE in
    restart)
        (($(starts rd-hello-service) >= 2)) || fail "hello service was not restarted"
        (($(starts rd-servicemanager) >= 2)) || fail "service manager was not restarted"
        awk '/\[SUPERVISOR\] rd-servicemanager exited/ { died = 1 }
             died && /\[PROBE\] ok/ { recovered = 1 }
             END { exit !recovered }' "$LOG" || fail "no calls succeeded after the manager died"
        ;;
    shutdown)
        (($(count "[SHUTDOWN] PowerOff") == 1)) || fail "init did not power off"
        (($(count "[SUPERVISOR] Killing") == 0)) || fail "a service ignored SIGTERM"
        ;;
    soak)
        for service in "${SERVICES[@]}"; do
            (($(starts "$service") == 1)) || fail "$service restarted"
        done
        (($(count "[PROBE] ok") >= 200)) || fail "calls stopped succeeding"
        (($(count "[PROBE] waiting") <= 5)) || fail "calls failed repeatedly"
        ;;
esac
echo "[PASS] $MODE"
