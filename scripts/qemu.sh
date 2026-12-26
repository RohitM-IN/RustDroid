#!/usr/bin/env bash
# Boots RustDroid on the serial console. Extra arguments are passed to rd-init.
# Exit QEMU with Ctrl+A, then X.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

KERNEL=dist/rustdroid-kernel
INITRAMFS=dist/rustdroid-initramfs.cpio.gz
[[ -s $KERNEL && -s $INITRAMFS ]] || { echo "Image missing: run scripts/build.sh"; exit 1; }

CMDLINE="console=ttyS0 rdinit=/usr/bin/rd-init panic=1"
(($#)) && CMDLINE+=" -- $*"

exec qemu-system-x86_64 -machine q35 -cpu qemu64 -smp 2 -m 1024 \
    -kernel "$KERNEL" -initrd "$INITRAMFS" -append "$CMDLINE" \
    -display none -serial stdio -monitor none -no-reboot
