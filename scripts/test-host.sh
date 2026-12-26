#!/usr/bin/env bash
# Format, lint, unit tests and static-link check.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
TARGET=x86_64-unknown-linux-musl

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked --target "$TARGET"

for bin in rd-init rd-hello-service; do
    path="$CARGO_TARGET_DIR/$TARGET/release/$bin"
    if readelf -l "$path" | grep -q INTERP; then
        echo "[FAIL] $bin is dynamically linked"
        exit 1
    fi
done
echo "[PASS] host checks"
