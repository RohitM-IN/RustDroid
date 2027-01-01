#!/usr/bin/env bash
# Builds userspace, kernel and initramfs into dist/.
# Usage: build.sh            RD_ARCH=aarch64 builds for ARM64 instead of x86-64, without the browser
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts/trim.sh

export RD_ARCH=${RD_ARCH:-x86_64}
TARGET=$RD_ARCH-unknown-linux-musl
FRAGMENTS=(board/qemu-x86_64/rustdroid.fragment)
KERNEL_FRAGMENTS=(board/qemu-x86_64/linux.fragment)
case $RD_ARCH in
    x86_64)
        OUT=/work/br-output DEFCONFIG=qemu_x86_64_defconfig KERNEL_IMAGE=bzImage
        NAME=rustdroid TOOLCHAIN=X86_64 ;;
    aarch64)
        OUT=/work/br-output-aarch64 DEFCONFIG=qemu_aarch64_virt_defconfig KERNEL_IMAGE=Image
        NAME=rustdroid-aarch64 TOOLCHAIN=AARCH64
        FRAGMENTS+=(board/qemu-aarch64/rustdroid.fragment)
        KERNEL_FRAGMENTS+=(board/qemu-aarch64/linux.fragment)
        # Nothing in the userspace is C, so Rust's own linker is all the cross build needs.
        export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld ;;
    *) echo "RD_ARCH is x86_64 or aarch64, not $RD_ARCH"; exit 2 ;;
esac

echo "[1/3] Building Rust userspace"
cargo build --workspace --release --locked --target "$TARGET"
# The image is packed on this computer, so the packer is needed for it too.
cargo build --release --locked -p rd-package --bin rd-pack --target "$(uname -m)-unknown-linux-musl"

echo "[2/3] Configuring Buildroot"
# Buildroot cannot apply a toolchain or package change to an existing tree.
STAMP=$(cat "${FRAGMENTS[@]}" "${KERNEL_FRAGMENTS[@]}" "/opt/buildroot/configs/$DEFCONFIG" | sha256sum)
if [[ -d $OUT/build && "$(cat "$OUT/config.stamp" 2>/dev/null)" != "$STAMP" ]]; then
    echo "Buildroot configuration changed: starting its tree again"
    find "$OUT" -mindepth 1 -delete
fi
make -C /opt/buildroot O="$OUT" "$DEFCONFIG"
cat "${FRAGMENTS[@]}" >> "$OUT/.config"
make -C "$OUT" olddefconfig
# olddefconfig silently drops symbols it does not recognise.
for key in "BR2_TOOLCHAIN_EXTERNAL_BOOTLIN_${TOOLCHAIN}_GLIBC_STABLE=y" BR2_CCACHE=y BR2_TARGET_ROOTFS_CPIO=y BR2_TARGET_ROOTFS_CPIO_GZIP=y post-build.sh \
    BR2_PACKAGE_WPA_SUPPLICANT=y BR2_PACKAGE_WPA_SUPPLICANT_CTRL_IFACE=y BR2_PACKAGE_HOSTAPD=y \
    BR2_PACKAGE_WPA_SUPPLICANT_WPA3=y BR2_PACKAGE_HOSTAPD_WPA3=y \
    BR2_PACKAGE_IW=y BR2_PACKAGE_IPROUTE2=y 'BR2_LINUX_KERNEL_VERSION="6.18.71"'; do
    grep -q -- "$key" "$OUT/.config" || { echo "Buildroot config lost: $key"; exit 1; }
done

echo "[3/3] Building Linux and root filesystem"
make -C "$OUT" -j"${JOBS:-8}"

# The kernel also drops options whose dependencies are unmet.
while read -r option; do
    # ARM64 has no way to add to what it is booted with; qemu.sh says it there instead.
    [[ $RD_ARCH == aarch64 && $option == CONFIG_CMDLINE_BOOL=y ]] && continue
    grep -qx -- "$option" "$OUT"/build/linux-[0-9]*/.config || { echo "Kernel config lost: $option"; exit 1; }
done < <(grep -h '^CONFIG_' "${KERNEL_FRAGMENTS[@]}")
# Nor may anything turned off have been turned on again by what depends on it.
while read -r _ option _; do
    ! grep -q -- "^$option=" "$OUT"/build/linux-[0-9]*/.config || { echo "Kernel config kept: $option"; exit 1; }
done < <(grep -h '^# CONFIG_.* is not set$' "${KERNEL_FRAGMENTS[@]}")
echo "$STAMP" >"$OUT/config.stamp"
mkdir -p dist
cp "$OUT/images/$KERNEL_IMAGE" "dist/$NAME-kernel"
cp "$OUT/images/rootfs.cpio.gz" "dist/$NAME-initramfs.cpio.gz"
echo "Built dist/$NAME-kernel and dist/$NAME-initramfs.cpio.gz"

# An image built before the browser was added lacks its compiler and libraries.
if [[ $RD_ARCH != x86_64 ]]; then
    echo "Browser left out: it is built for x86-64 only"
elif [[ ${RD_BROWSER:-1} == 0 ]]; then
    echo "Browser left out (RD_BROWSER=0)"
elif command -v clang >/dev/null; then
    scripts/build-browser.sh
else
    echo "[WARN] Browser left out: rebuild the image with docker compose build"
fi
