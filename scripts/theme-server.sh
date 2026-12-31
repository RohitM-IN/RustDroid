#!/usr/bin/env bash
# Serves the themes in themes/store to the emulator, as a theme store would. Run it where QEMU
# runs, which the guest reaches at 10.0.2.2.
set -euo pipefail
exec python3 -m http.server "${1:-8088}" --bind 127.0.0.1 --directory "$(dirname "${BASH_SOURCE[0]}")/../themes/store"
