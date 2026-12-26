#!/usr/bin/env bash
# Format, lint, unit tests and static-link check.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
TARGET=x86_64-unknown-linux-musl

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked --target "$TARGET"

for bin in rd-init rd-servicemanager rd-logd rd-configd rd-eventd rd-hello-service rd-probe rd-probe-app rd-packaged rd-compositor rd-sketch rd-appmanager rd-bar rd-permissiond rd-dialog rd-sandbox rd-info rd-launcher rd-settings rd-storaged rd-netd; do
    path="$CARGO_TARGET_DIR/$TARGET/release/$bin"
    if readelf -l "$path" | grep -q INTERP; then
        echo "[FAIL] $bin is dynamically linked"
        exit 1
    fi
done
# The sample application is a workspace of its own, as applications outside this repository are.
cargo fmt --manifest-path examples/tally/Cargo.toml -- --check
cargo clippy --manifest-path examples/tally/Cargo.toml --locked -- -D warnings
echo "[PASS] host checks"
