#!/usr/bin/env bash
# Run by Buildroot: installs RustDroid userspace into the target filesystem.
set -euo pipefail

TARGET_DIR="${1:?Missing Buildroot target directory}"
BIN_DIR="${CARGO_TARGET_DIR:?}/x86_64-unknown-linux-musl/release"

for bin in rd-init rd-hello-service; do
    install -D -m 0755 "$BIN_DIR/$bin" "$TARGET_DIR/usr/bin/$bin"
done
