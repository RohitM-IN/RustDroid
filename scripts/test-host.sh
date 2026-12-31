#!/usr/bin/env bash
# Format, lint, unit tests and static-link check.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts/trim.sh
TARGET=x86_64-unknown-linux-musl

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked --target "$TARGET"

source scripts/programs.sh
for bin in "${SYSTEM_PROGRAMS[@]}" "${BUNDLED_APPS[@]%%:*}"; do
    path="$CARGO_TARGET_DIR/$TARGET/release/$bin"
    if readelf -l "$path" | grep -q INTERP; then
        echo "[FAIL] $bin is dynamically linked"
        exit 1
    fi
done
# The sample application is a workspace of its own, as applications outside this repository are.
cargo fmt --manifest-path examples/tally/Cargo.toml -- --check
cargo clippy --manifest-path examples/tally/Cargo.toml --locked -- -D warnings
cargo fmt --manifest-path examples/gallery/Cargo.toml -- --check
cargo clippy --manifest-path examples/gallery/Cargo.toml --locked -- -D warnings
if command -v clang >/dev/null; then
    cargo fmt --manifest-path crates/rd-browser/Cargo.toml -- --check
    CARGO_TARGET_DIR="$CARGO_TARGET_DIR/browser" \
        cargo clippy --manifest-path crates/rd-browser/Cargo.toml --release --locked -- -D warnings
else
    echo "[WARN] Browser not checked: rebuild the image with docker compose build"
fi
echo "[PASS] host checks"
