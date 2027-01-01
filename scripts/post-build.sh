#!/usr/bin/env bash
# Run by Buildroot: installs RustDroid userspace into the target filesystem.
set -euo pipefail

TARGET_DIR="${1:?Missing Buildroot target directory}"
BIN_DIR="${CARGO_TARGET_DIR:?}/${RD_ARCH:-x86_64}-unknown-linux-musl/release"
# The packer runs here, whatever the image is for.
RD_PACK="${CARGO_TARGET_DIR:?}/$(uname -m)-unknown-linux-musl/release/rd-pack"
OVERLAY=/src/board/qemu-x86_64/rootfs-overlay

source /src/scripts/programs.sh
for bin in "${SYSTEM_PROGRAMS[@]}"; do
    install -D -m 0755 "$BIN_DIR/$bin" "$TARGET_DIR/usr/bin/$bin"
done

# Replace, so that removed service files do not linger in the image.
rm -rf "$TARGET_DIR/etc/rustdroid"
cp -r "$OVERLAY/etc/rustdroid" "$TARGET_DIR/etc/rustdroid"
# What this model's screen is like, where applications can read it too.
install -D -m 0644 "$OVERLAY/../device.conf" "$TARGET_DIR/usr/share/rustdroid/device.conf"

# The network service writes which servers translate names.
ln -sfn /run/rd/resolv.conf "$TARGET_DIR/etc/resolv.conf"

# Applications that come with the system, as packages. Their key is made for this image.
BUNDLED="$TARGET_DIR/usr/share/rustdroid/apps"
rm -rf "$BUNDLED" "$TARGET_DIR/usr/bin/rd-sketch" "$TARGET_DIR/usr/bin/rd-demo"
mkdir -p "$BUNDLED"
SYSTEM=$(mktemp -d)
"$RD_PACK" keygen "$SYSTEM.key" >/dev/null
for app in "${BUNDLED_APPS[@]}"; do
    IFS=: read -r program name <<<"$app"
    cp "/src/crates/$program/manifest.toml" "$SYSTEM/manifest.toml"
    cp "$BIN_DIR/$program" "$SYSTEM/app"
    "$RD_PACK" build "$SYSTEM" "$SYSTEM.key" "$BUNDLED/$name.rdpkg"
done
rm -rf "$SYSTEM" "$SYSTEM.key"

# Packages for the boot test to install: two versions, and one signed by somebody else.
TEST=$(mktemp -d)
PACKAGES="$TARGET_DIR/usr/share/rustdroid/test-packages"
rm -rf "$PACKAGES"
mkdir -p "$PACKAGES" "$TEST/app"
cp "$BIN_DIR/rd-probe-app" "$TEST/app/app"
"$RD_PACK" keygen "$TEST/key" >/dev/null
"$RD_PACK" keygen "$TEST/other" >/dev/null
for package in v1:1:key v2:2:key stranger:3:other; do
    IFS=: read -r name version key <<<"$package"
    printf 'id = "org.example.test"\nname = "Test"\nversion = %s\n' "$version" >"$TEST/app/manifest.toml"
    "$RD_PACK" build "$TEST/app" "$TEST/$key" "$PACKAGES/$name.rdpkg"
done
rm -rf "$TEST"

# The font, and the licence that must travel with it.
rm -rf "$TARGET_DIR"/usr/share/rustdroid/font*
FONTS="$TARGET_DIR/usr/share/rustdroid/fonts"
# name:regular:heavier
for face in \
    inter:opentype/inter/Inter-Regular.otf:opentype/inter/Inter-SemiBold.otf \
    lato:truetype/lato/Lato-Regular.ttf:truetype/lato/Lato-Bold.ttf \
    comfortaa:truetype/comfortaa/Comfortaa-Regular.ttf:truetype/comfortaa/Comfortaa-Bold.ttf \
    quicksand:truetype/quicksand/Quicksand-Regular.ttf:truetype/quicksand/Quicksand-Bold.ttf \
    plex:truetype/ibm-plex/IBMPlexSerif-Regular.ttf:truetype/ibm-plex/IBMPlexSerif-SemiBold.ttf; do
    IFS=: read -r name regular heavier <<<"$face"
    install -D -m 0644 "/usr/share/fonts/$regular" "$FONTS/$name-regular"
    install -D -m 0644 "/usr/share/fonts/$heavier" "$FONTS/$name-semibold"
done
for package in inter lato comfortaa quicksand ibm-plex; do
    install -D -m 0644 "/usr/share/doc/fonts-$package/copyright" "$FONTS/$package.LICENSE"
done
