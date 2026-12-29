#!/usr/bin/env bash
# Flashes and boots a virtual device: a good system, then a broken one that must be dropped.
# Needs what scripts/build.sh made.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export RD_DEVICES="$work/devices" RD_KEY="$work/key" RD_SD_DISK=none
LOG=dist/flash-test.log
fail() { echo "[FAIL] $1"; tail -n 60 "$LOG"; exit 1; }
rdvm() { timeout 600 scripts/rdvm.sh "$@" </dev/null >>"$LOG" 2>&1; }
status() { scripts/rdvm.sh status phone | grep -Fq -- "$1" || fail "expected: $1"; }
: >"$LOG"

echo "[TEST] flash: a good system"
scripts/rom.sh "$work/good.rdrom" 1.0 >>"$LOG" 2>&1 || fail "cannot build the ROM"
rdvm create phone || fail "create"
rdvm flash phone "$work/good.rdrom" || fail "flash"
status "pending  slot a (1.0)"
[[ ! -s dist/rustdroid-browser.img || -s $RD_DEVICES/phone/a/browser.img ]] || fail "the browser was not flashed"
rdvm boot phone --until-ready || fail "the first boot"
status "active   slot a (1.0)"
[[ ! -s dist/rustdroid-browser.img ]] || grep -Fq "[BOOT] Browser mounted" "$LOG" || fail "the flashed browser was not mounted"

echo "[TEST] flash: a system that does not boot"
echo "not an initramfs" >"$work/broken"
cargo run -q --release --locked -p rd-rom --bin rd-rom -- build dist/rustdroid-kernel "$work/broken" \
    "$RD_KEY" "$work/broken.rdrom" 2.0 >>"$LOG" 2>&1 || fail "cannot build the broken ROM"
rdvm flash phone "$work/broken.rdrom" || fail "flash of the broken ROM"
rdvm boot phone --until-ready || fail "the device did not fall back"
grep -Fq "slot b (2.0) did not boot and is dropped; data restored" "$LOG" || fail "not dropped"
(($(grep -Fc "[RDVM] booting slot b" "$LOG") == 2)) || fail "not tried twice"
status "active   slot a (1.0)"
status "pending  none"

echo "[TEST] flash: an upgrade, and back"
scripts/rom.sh "$work/next.rdrom" 3.0 >>"$LOG" 2>&1 || fail "cannot build the second ROM"
rdvm flash phone "$work/next.rdrom" || fail "flash of the second ROM"
rdvm boot phone --until-ready || fail "the upgrade did not boot"
status "active   slot b (3.0)"
rdvm rollback phone || fail "rollback"
status "active   slot a (1.0)"
echo "[PASS] flash"
