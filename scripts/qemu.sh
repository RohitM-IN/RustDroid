#!/usr/bin/env bash
# Boots RustDroid on the serial console. Extra arguments are passed to rd-init.
# Exit QEMU with Ctrl+A, then X.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

KERNEL=dist/rustdroid-kernel
INITRAMFS=dist/rustdroid-initramfs.cpio.gz
[[ -s $KERNEL && -s $INITRAMFS ]] || { echo "Image missing: run scripts/build.sh"; exit 1; }

# No blinking cursor on the screen, and no blanking after idle time.
CMDLINE="console=ttyS0 rdinit=/usr/bin/rd-init panic=1 vt.global_cursor_default=0 consoleblank=0"
(($#)) && CMDLINE+=" -- $*"

# The data partition keeps its contents between boots; delete the file to reset it.
DATA="${RD_DATA_DISK:-dist/rustdroid-data.img}"
if [[ ! -f $DATA ]]; then
    truncate -s 64M "$DATA"
    mkfs.ext4 -q -F "$DATA"
fi

exec qemu-system-x86_64 -machine q35 -cpu qemu64 -smp 2 -m 1024 \
    -kernel "$KERNEL" -initrd "$INITRAMFS" -append "$CMDLINE" \
    -drive "file=$DATA,if=virtio,format=raw" \
    -vga std -nic user,model=virtio-net-pci,restrict=on \
    -display none -serial stdio -monitor "${RD_MONITOR:-none}" -no-reboot
