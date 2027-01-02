#!/usr/bin/env bash
# Builds and packs an application, and optionally boots RustDroid with it installed.
# Usage: app.sh DIRECTORY [run [rd-init arguments]]
set -euo pipefail
# The package is written to RD_PACKAGE (default dist/NAME.rdpkg) and signed with RD_KEY (default
# dist/developer.key, made if missing).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

(($# >= 1)) && [[ -f $1/manifest.toml ]] ||
    { echo "usage: $0 DIRECTORY [run]; DIRECTORY needs manifest.toml, and Cargo.toml for a program"; exit 2; }
APP=$1
RD_ARCH=${RD_ARCH:-x86_64}
TARGET=$RD_ARCH-unknown-linux-musl
IMAGE=rustdroid
if [[ $RD_ARCH != x86_64 ]]; then
    IMAGE=rustdroid-$RD_ARCH
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
fi
KEY=${RD_KEY:-dist/developer.key}
NAME=$(basename "$(realpath "$APP")")
PACKAGE=${RD_PACKAGE:-dist/$NAME.rdpkg}
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

pack() { cargo run -q --release --locked -p rd-package --bin rd-pack -- "$@"; }

mkdir -p "$STAGE/package" dist
cp "$APP/manifest.toml" "$STAGE/package/"
# A package of looks (`kind = "looks"`) is its assets alone: there is nothing to compile.
if ! grep -q '^kind *= *"looks"' "$APP/manifest.toml"; then
    PROGRAM=$(cargo build --release --target "$TARGET" --manifest-path "$APP/Cargo.toml" \
        --message-format=json-render-diagnostics |
        python3 -c 'import json, sys
found = [m["executable"] for m in map(json.loads, sys.stdin) if m.get("executable")]
if len(found) != 1:
    sys.exit("the application must build exactly one program")
print(found[0])')
    cp "$PROGRAM" "$STAGE/package/app"
fi
[[ -d $APP/assets ]] && cp -r "$APP/assets" "$STAGE/package/"
# The application's own icon, turned into what the device draws.
if [[ -f $APP/icon.svg ]]; then
    mkdir -p "$STAGE/package/assets"
    cargo run -q --release --locked -p rd-icons -- --app "$APP/icon.svg" "$STAGE/package/assets/icon.rdicon"
fi
if [[ ! -f $KEY ]]; then
    pack keygen "$KEY"
    echo "New developer key $KEY: keep it; updates must be signed with it."
fi
pack build "$STAGE/package" "$KEY" "$PACKAGE"
pack verify "$PACKAGE"
echo "Built $PACKAGE"

[[ ${2:-} == run ]] || exit 0
INITRAMFS=dist/$IMAGE-initramfs.cpio.gz
[[ -s $INITRAMFS ]] || { echo "Image missing: run scripts/build.sh"; exit 1; }
# The kernel unpacks archives that follow one another, so the package is added to the image.
(
    umask 022
    mkdir -p "$STAGE/root/usr/share/rustdroid/sideload"
    install -m 0644 "$PACKAGE" "$STAGE/root/usr/share/rustdroid/sideload/"
    cd "$STAGE/root"
    find usr | cpio --quiet -o -H newc -R 0:0 | gzip
) >"$STAGE/extra.gz"
cat "$INITRAMFS" "$STAGE/extra.gz" >"$STAGE/initramfs.gz"
shift 2
RD_INITRAMFS="$STAGE/initramfs.gz" scripts/qemu.sh "$@"
