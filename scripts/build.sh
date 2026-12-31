#!/usr/bin/env bash
# Builds userspace, kernel and initramfs into dist/.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts/trim.sh

OUT=/work/br-output
TARGET=x86_64-unknown-linux-musl

echo "[1/3] Building Rust userspace"
cargo build --workspace --release --locked --target "$TARGET"

echo "[2/3] Configuring Buildroot"
# Buildroot cannot apply a toolchain or package change to an existing tree.
STAMP=$(cat board/qemu-x86_64/rustdroid.fragment board/qemu-x86_64/linux.fragment /opt/buildroot/configs/qemu_x86_64_defconfig | sha256sum)
if [[ -d $OUT/build && "$(cat "$OUT/config.stamp" 2>/dev/null)" != "$STAMP" ]]; then
    echo "Buildroot configuration changed: starting its tree again"
    find "$OUT" -mindepth 1 -delete
fi
make -C /opt/buildroot O="$OUT" qemu_x86_64_defconfig
cat board/qemu-x86_64/rustdroid.fragment >> "$OUT/.config"
make -C "$OUT" olddefconfig
# olddefconfig silently drops symbols it does not recognise.
for key in BR2_TOOLCHAIN_EXTERNAL_BOOTLIN_X86_64_GLIBC_STABLE=y BR2_CCACHE=y BR2_TARGET_ROOTFS_CPIO=y BR2_TARGET_ROOTFS_CPIO_GZIP=y post-build.sh \
    BR2_PACKAGE_WPA_SUPPLICANT=y BR2_PACKAGE_HOSTAPD=y BR2_PACKAGE_IW=y BR2_PACKAGE_IPROUTE2=y; do
    grep -q -- "$key" "$OUT/.config" || { echo "Buildroot config lost: $key"; exit 1; }
done

echo "[3/3] Building Linux and root filesystem"
make -C "$OUT" -j"${JOBS:-8}"

# The kernel also drops options whose dependencies are unmet.
while read -r option; do
    grep -qx -- "$option" "$OUT"/build/linux-[0-9]*/.config || { echo "Kernel config lost: $option"; exit 1; }
done < <(grep '^CONFIG_' board/qemu-x86_64/linux.fragment)
# Nor may anything turned off have been turned on again by what depends on it.
while read -r _ option _; do
    ! grep -q -- "^$option=" "$OUT"/build/linux-[0-9]*/.config || { echo "Kernel config kept: $option"; exit 1; }
done < <(grep '^# CONFIG_.* is not set$' board/qemu-x86_64/linux.fragment)
echo "$STAMP" >"$OUT/config.stamp"
mkdir -p dist
cp "$OUT/images/bzImage" dist/rustdroid-kernel
cp "$OUT/images/rootfs.cpio.gz" dist/rustdroid-initramfs.cpio.gz
echo "Built dist/rustdroid-kernel and dist/rustdroid-initramfs.cpio.gz"

# An image built before the browser was added lacks its compiler and libraries.
if [[ ${RD_BROWSER:-1} == 0 ]]; then
    echo "Browser left out (RD_BROWSER=0)"
elif command -v clang >/dev/null; then
    scripts/build-browser.sh
else
    echo "[WARN] Browser left out: rebuild the image with docker compose build"
fi
