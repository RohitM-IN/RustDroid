#!/usr/bin/env bash
# Boots RustDroid on the serial console. Extra arguments are passed to rd-init.
# Exit QEMU with Ctrl+A, then X.
# With RD_VNC=1 the screen is served over VNC on container port 5900; see docs/BUILDING.md.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

KERNEL=dist/rustdroid-kernel
INITRAMFS=${RD_INITRAMFS:-dist/rustdroid-initramfs.cpio.gz}
[[ -s $KERNEL && -s $INITRAMFS ]] || { echo "Image missing: run scripts/build.sh"; exit 1; }

CMDLINE="console=ttyS0 rdinit=/usr/bin/rd-init panic=1"
(($#)) && CMDLINE+=" -- $*"

# The data partition keeps its contents between boots; delete the file to reset it.
DATA="${RD_DATA_DISK:-dist/rustdroid-data.img}"
if [[ ! -f $DATA ]]; then
    truncate -s 64M "$DATA"
    mkfs.ext4 -q -F "$DATA"
fi

SCREEN=(-display none)
# Listens on every interface of the container; publish the port to localhost only.
[[ -n ${RD_VNC:-} ]] && SCREEN+=(-vnc 0.0.0.0:0)

# `RD_QMP` opens a control socket, used by the hardware test.
[[ -n ${RD_QMP:-} ]] && SCREEN+=(-qmp "$RD_QMP")

# Hardware virtualisation where the host offers it: emulating the processor is ten times slower.
if [[ ! -w /dev/kvm ]]; then
    echo "[WARN] /dev/kvm is not usable: emulating, which is slow. See docs/BUILDING.md."
fi

exec qemu-system-x86_64 -machine q35 -accel kvm -accel tcg -cpu max -smp 2 -m 1024 \
    -kernel "$KERNEL" -initrd "$INITRAMFS" -append "$CMDLINE" \
    -drive "file=$DATA,if=virtio,format=raw" \
    -device virtio-tablet-pci \
    -vga none -device VGA,edid=on,xres=720,yres=1440 -nic user,model=virtio-net-pci,restrict=on \
    "${SCREEN[@]}" -serial stdio -monitor none -no-reboot
