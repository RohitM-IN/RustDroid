#!/usr/bin/env bash
# Virtual devices with two system slots; see crates/rd-vm/README.md.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
exec cargo run -q --release --locked -p rd-vm --bin rdvm -- "$@"
