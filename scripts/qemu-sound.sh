#!/usr/bin/env bash
# As qemu.sh, with what is played served on container port 5998; see docs/BUILDING.md.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

fifo=$(mktemp -u)
mkfifo "$fifo"
python3 scripts/sound-relay.py "$fifo" 5998 &
RD_AUDIO_OUT="$fifo" exec scripts/qemu.sh "$@"
