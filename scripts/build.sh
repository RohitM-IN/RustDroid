#!/usr/bin/env bash
# Builds userspace, kernel and initramfs into dist/.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

OUT=/work/br-output
TARGET=x86_64-unknown-linux-musl

echo "[1/3] Building Rust userspace"
cargo build --workspace --release --locked --target "$TARGET"

echo "[2/3] Configuring Buildroot"
make -C /opt/buildroot O="$OUT" qemu_x86_64_defconfig
cat board/qemu-x86_64/rustdroid.fragment >> "$OUT/.config"
make -C "$OUT" olddefconfig
# olddefconfig silently drops symbols it does not recognise.
for key in BR2_TARGET_ROOTFS_CPIO=y BR2_TARGET_ROOTFS_CPIO_GZIP=y post-build.sh; do
    grep -q -- "$key" "$OUT/.config" || { echo "Buildroot config lost: $key"; exit 1; }
done

echo "[3/3] Building Linux and root filesystem"
make -C "$OUT" -j"${JOBS:-8}"

mkdir -p dist
cp "$OUT/images/bzImage" dist/rustdroid-kernel
cp "$OUT/images/rootfs.cpio.gz" dist/rustdroid-initramfs.cpio.gz
echo "Built dist/rustdroid-kernel and dist/rustdroid-initramfs.cpio.gz"
