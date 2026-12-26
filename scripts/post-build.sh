#!/usr/bin/env bash
# Run by Buildroot: installs RustDroid userspace into the target filesystem.
set -euo pipefail

TARGET_DIR="${1:?Missing Buildroot target directory}"
BIN_DIR="${CARGO_TARGET_DIR:?}/x86_64-unknown-linux-musl/release"
OVERLAY=/src/board/qemu-x86_64/rootfs-overlay

for bin in rd-init rd-servicemanager rd-logd rd-configd rd-eventd rd-hello-service rd-probe rd-compositor rd-demo rd-launcher rd-settings rd-storaged rd-netd; do
    install -D -m 0755 "$BIN_DIR/$bin" "$TARGET_DIR/usr/bin/$bin"
done

# Replace, so that removed service files do not linger in the image.
rm -rf "$TARGET_DIR/etc/rustdroid"
cp -r "$OVERLAY/etc/rustdroid" "$TARGET_DIR/etc/rustdroid"

# The font, and the licence that must travel with it.
install -D -m 0644 /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf \
    "$TARGET_DIR/usr/share/rustdroid/font.ttf"
install -D -m 0644 /usr/share/doc/fonts-dejavu-core/copyright \
    "$TARGET_DIR/usr/share/rustdroid/font.LICENSE"
