#!/usr/bin/env bash
# Checks every package used against the list of known security flaws.
# Needs `cargo install cargo-audit`.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# In the browser only, pinned by Servo 0.9.0, the newest there is. Remove once Servo moves on:
# RUSTSEC-2026-0594 is `cookie`, RUSTSEC-2026-0459 is the SQLite in `libsqlite3-sys`.
BROWSER=(--ignore RUSTSEC-2026-0594 --ignore RUSTSEC-2026-0459)
for lock in Cargo.lock examples/*/Cargo.lock fuzz/Cargo.lock; do
    [[ -f $lock ]] && cargo audit --file "$lock"
done
cargo audit --file crates/rd-browser/Cargo.lock "${BROWSER[@]}"
