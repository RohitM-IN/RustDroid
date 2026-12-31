#!/usr/bin/env bash
# Builds the development image and removes the ones it replaces. Runs on this computer, not in
# the container. Use it instead of `docker compose build`.
# Usage: image.sh            RD_ENGINE=podman or docker; whichever is there, if not said
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

ENGINE=${RD_ENGINE:-$(command -v podman >/dev/null && echo podman || echo docker)}
# Podman builds by itself: through compose it asks for Docker Desktop's credential helper.
if [[ $ENGINE == *podman ]]; then
    "$ENGINE" build -t rustdroid-dev "$@" docker
else
    "$ENGINE" compose build "$@"
fi
# Only untagged images of this project's: nothing else on the computer is touched.
"$ENGINE" image prune --force --filter label=org.rustdroid.image
"$ENGINE" system df

# Where Podman runs in a machine of its own, its disk file gives back to this computer only what
# is trimmed. In a directory of its own, as the SSH client on Windows leaves a file called NUL.
if [[ $ENGINE == *podman ]] && "$ENGINE" machine inspect >/dev/null 2>&1; then
    SCRATCH=$(mktemp -d)
    (cd "$SCRATCH" && "$ENGINE" machine ssh 'sudo fstrim /') || echo "[IMAGE] could not trim the machine's disk"
    rm -rf "$SCRATCH"
fi
