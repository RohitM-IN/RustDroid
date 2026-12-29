#!/usr/bin/env bash
# Packs what scripts/build.sh made into a signed ROM. Usage: rom.sh [OUT [VERSION]]
# Signed with RD_KEY (default dist/developer.key, made if missing).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

KERNEL=dist/rustdroid-kernel
INITRAMFS=dist/rustdroid-initramfs.cpio.gz
[[ -s $KERNEL && -s $INITRAMFS ]] || { echo "Image missing: run scripts/build.sh"; exit 1; }
KEY=${RD_KEY:-dist/developer.key}
OUT=${1:-dist/rustdroid.rdrom}

# Usage: tool PACKAGE BINARY arguments
tool() { cargo run -q --release --locked -p "$1" --bin "$2" -- "${@:3}"; }
if [[ ! -f $KEY ]]; then
    tool rd-package rd-pack keygen "$KEY"
    echo "New developer key $KEY: keep it; a device accepts updates only from the key it knows."
fi
# The web browser goes in too, so that the ROM is all a device needs. `RD_BROWSER=0` leaves it out.
BROWSER=()
if [[ ${RD_BROWSER:-1} != 0 && -s dist/rustdroid-browser.img ]]; then
    BROWSER=(--browser dist/rustdroid-browser.img)
fi
tool rd-rom rd-rom build "$KERNEL" "$INITRAMFS" "$KEY" "$OUT" ${2:+"$2"} ${BROWSER[@]+"${BROWSER[@]}"}
tool rd-rom rd-rom verify "$OUT"
