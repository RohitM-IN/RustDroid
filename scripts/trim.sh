#!/usr/bin/env bash
# Drops the unit tests' output once it is over RD_CACHE_GB (default 8), so that the build cache
# cannot fill the disk. Cargo builds it again when next asked.
set -euo pipefail
DEBUG=${CARGO_TARGET_DIR:-$(dirname "${BASH_SOURCE[0]}")/../target}/debug
LIMIT=${RD_CACHE_GB:-8}

[[ -d $DEBUG ]] || exit 0
SIZE=$(du -s --block-size=1G "$DEBUG" | cut -f1)
((SIZE > LIMIT)) || exit 0
echo "[CACHE] $DEBUG is $SIZE GB, over $LIMIT: removing it"
rm -rf "$DEBUG"
