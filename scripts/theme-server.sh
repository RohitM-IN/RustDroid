#!/usr/bin/env bash
# Serves a theme store to the emulator: the files in themes/store, and the theme apps among the
# examples, packed. Run it where QEMU runs, which the guest reaches at 10.0.2.2.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
SERVED=$(mktemp -d)
cp themes/store/* "$SERVED/"

KEY=${RD_KEY:-dist/developer.key}
pack() { cargo run -q --release --locked -p rd-package --bin rd-pack -- "$@"; }
mkdir -p dist
[[ -f $KEY ]] || pack keygen "$KEY"
for app in examples/*/; do
    grep -qs '^kind *= *"looks"' "$app/manifest.toml" || continue
    id=$(sed -n 's/^id *= *"\(.*\)"/\1/p' "$app/manifest.toml" | tr -d '\r')
    pack build "$app" "$KEY" "$SERVED/$id.rdpkg"
done
echo "[STORE] serving on port ${1:-8088}"
exec python3 -m http.server "${1:-8088}" --bind 127.0.0.1 --directory "$SERVED"
