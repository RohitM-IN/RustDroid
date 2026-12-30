#!/usr/bin/env bash
# Feeds damaged files to what reads files from elsewhere. Usage: fuzz.sh [seconds each] [target...]
# Needs nightly Rust and `cargo install cargo-fuzz`. A file that breaks a reader is left in
# fuzz/artifacts/.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../fuzz"
SECONDS_EACH=${1:-60}
shift || true
(($#)) || set -- package picture sound
cargo run --quiet --bin seeds
for target in "$@"; do
    mkdir -p "corpus/$target"
    # The sound reader is built as shipped, without overflow checks: `symphonia` overflows
    # harmlessly on some damaged files (a WAV with a great many channels), which would stop
    # every run there.
    build=()
    [[ $target != sound ]] || build=(--release)
    cargo +nightly fuzz run ${build[@]+"${build[@]}"} "$target" "corpus/$target" "seeds/$target" -- \
        -max_total_time="$SECONDS_EACH" -max_len=65536 -rss_limit_mb=2048 -timeout=20
done
