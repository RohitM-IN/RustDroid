#!/usr/bin/env bash
# Loads a page in the browser's engine without building the system or booting it, to look into a
# site. Run it in the build container. Usage: probe-browser.sh URL [SECONDS [SCRIPT]]
# The picture of the page is left in dist/probe.ppm. RD_FEATURES names features to build with.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:?}/browser"
cargo build -q --release --locked --manifest-path crates/rd-browser/Cargo.toml --example probe --features "${RD_FEATURES:-}"
mkdir -p dist
cd dist
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp}"
"$CARGO_TARGET_DIR/release/examples/probe" "$@"
