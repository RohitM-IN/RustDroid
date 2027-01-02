#!/usr/bin/env bash
# Tests only what has changed. The whole suite, test-all.sh, is for merging into main.
# Usage: test-changed.sh [--list] [commit to compare with, the pushed branch unless said]
#   --list says what would run and runs nothing.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts/trim.sh

LIST=0
[[ ${1:-} == --list ]] && { LIST=1; shift; }
BASE=${1:-$(git rev-parse --verify -q '@{upstream}' || echo origin/main)}

# What differs from BASE, committed or not, and what git does not know of yet.
mapfile -t FILES < <({ git diff --name-only --no-renames "$BASE"; git ls-files --others --exclude-standard; } | sort -u)

HARDWARE="hardware-look hardware-permissions hardware-apps hardware-system hardware-background"

# The boot tests that exercise each crate. Its unit tests and Clippy run whatever is here.
boots_of() {
    case $1 in
        rd-alsa) echo "audio music" ;;
        rd-hal-services) echo "audio music wifi" ;;
        rd-settings-network) echo "hardware-look hardware-permissions hardware-system wifi" ;;
        rd-music) echo "music" ;;
        rd-mediad) echo "sdk music" ;;
        rd-picture) echo "sdk music touch hardware-apps" ;;
        rd-browser) echo "browser" ;;
        rd-files) echo "hardware-apps touch" ;;
        rd-calculator) echo "hardware-apps" ;;
        rd-clock) echo "hardware-apps hardware-system hardware-background" ;;
        rd-notes) echo "hardware-apps hardware-background" ;;
        rd-sketch) echo "hardware-look hardware-apps" ;;
        rd-info) echo "hardware-permissions" ;;
        rd-themes) echo "hardware-look" ;;
        rd-http) echo "hardware-look download" ;;
        rd-downloadd | downloadd) echo "download" ;;
        rd-debug | rd-debugd | debugd) echo "bridge" ;;
        rd-settings | rd-settings-kit) echo "hardware-look hardware-permissions hardware-system lock" ;;
        rd-settings-privacy) echo "hardware-permissions lock" ;;
        rd-settings*) echo "hardware-look hardware-permissions hardware-system" ;;
        rd-launcher) echo "hardware-look hardware-system" ;;
        rd-lockscreen | rd-keyboard) echo "hardware-look hardware-background lock" ;;
        rd-notifyd) echo "hardware-look hardware-background" ;;
        rd-system-bars) echo "hardware-look hardware-background recents" ;;
        rd-appmanager) echo "hardware-permissions hardware-background recents reset" ;;
        rd-dialog | rd-permissiond) echo "hardware-permissions sdk" ;;
        rd-picker) echo "hardware-apps" ;;
        rd-timed) echo "hardware-system time" ;;
        rd-indexd) echo "music hardware-apps" ;;
        rd-package | rd-packaged | rd-sandbox) echo "sdk persist hardware-permissions" ;;
        rd-sdk) echo "sdk music hardware-apps" ;;
        rd-ui) echo "hardware-look hardware-apps music" ;;
        rd-compositor | rd-buffer | rd-hal | rd-hal-linux | rd-platform-*) echo "restart touch hardware-look" ;;
        rd-init | rd-service | rd-ipc-* | rd-common | rd-system-services) echo "restart shutdown persist reset" ;;
        rd-interfaces) echo "restart" ;;
        rd-probe | rd-hello-service) echo "restart persist" ;;
        # Run on the host; scripts/flash-test.sh tries them on a machine.
        rd-rom | rd-vm | rd-health) echo "" ;;
        # A crate not listed yet: better too much than nothing.
        *) echo "reset restart sdk gallery music touch lock wifi time browser audio persist shutdown $HARDWARE" ;;
    esac
}

CRATES=() BOOTS=() EXAMPLES=() HOST=0
for file in "${FILES[@]}"; do
    case $file in
        *.md | docs/*) ;;
        crates/*)
            crate=${file#crates/}
            crate=${crate%%/*}
            HOST=1
            CRATES+=("$crate")
            # A part of a library that only some tests reach.
            case $file in
                crates/rd-sdk/src/device/media.rs) BOOTS+=(sdk music) ;;
                crates/rd-sdk/src/design/*) BOOTS+=(hardware-apps gallery) ;;
                *) read -ra of <<<"$(boots_of "$crate")"; BOOTS+=(${of[@]+"${of[@]}"}) ;;
            esac
            ;;
        examples/tally/*) HOST=1 EXAMPLES+=(tally); BOOTS+=(sdk) ;;
        examples/gallery/*) HOST=1 EXAMPLES+=(gallery); BOOTS+=(gallery) ;;
        examples/download/*) HOST=1 EXAMPLES+=(download); BOOTS+=(download) ;;
        examples/crash/*) HOST=1 EXAMPLES+=(crash); BOOTS+=(bridge) ;;
        examples/*) HOST=1; name=${file#examples/}; EXAMPLES+=("${name%%/*}") ;;
        board/*/services/*.toml)
            service=$(basename "$file" .toml)
            read -ra of <<<"$(boots_of "$service")"
            BOOTS+=(${of[@]+"${of[@]}"})
            ;;
        board/*) BOOTS+=(restart hardware-look) ;;
        scripts/hardware.py) read -ra of <<<"$HARDWARE"; BOOTS+=("${of[@]}") ;;
        scripts/wifi-again.py) BOOTS+=(wifi) ;;
        scripts/ntp-server.py) BOOTS+=(time) ;;
        scripts/*-test.py) name=${file#scripts/}; BOOTS+=("${name%-test.py}") ;;
        # The harness itself: one boot shows that it still works.
        scripts/* | Cargo.toml | Cargo.lock) HOST=1; BOOTS+=(restart) ;;
    esac
done

# Each once, and nothing that has been removed.
once() { (($# == 0)) || printf '%s\n' "$@" | sort -u; }
mapfile -t CRATES < <(for c in $(once ${CRATES[@]+"${CRATES[@]}"}); do [[ ! -f crates/$c/Cargo.toml ]] || echo "$c"; done)
mapfile -t EXAMPLES < <(once ${EXAMPLES[@]+"${EXAMPLES[@]}"})
mapfile -t BOOTS < <(for b in $(once ${BOOTS[@]+"${BOOTS[@]}"}); do
    [[ $b != hardware-* && $b != sdk && $b != gallery && $b != download && $b != bridge && $b != recents && $b != reset && $b != music && $b != touch && $b != browser && $b != lock ]] || [[ -f scripts/$b-test.py ]] || continue
    echo "$b"
done)

echo "[CHANGED] ${#FILES[@]} files since $(git rev-parse --short "$BASE")"
echo "[CRATES] ${CRATES[*]:-none}"
echo "[BOOT TESTS] ${BOOTS[*]:-none}"
((LIST)) && exit 0

SECONDS=0
if ((HOST)); then
    cargo fmt --all --check
    TARGET=x86_64-unknown-linux-musl
    # rd-browser is outside the workspace, and needs glibc.
    mapfile -t OWN < <(for c in ${CRATES[@]+"${CRATES[@]}"}; do [[ $c == rd-browser ]] || echo "$c"; done)
    if ((${#OWN[@]})); then
        # Clippy for them and for whatever is built on them; unit tests for them alone.
        mapfile -t BUILT_ON < <(cargo metadata --format-version 1 | python3 -c '
import json, sys
data = json.load(sys.stdin)
names = {p["id"]: p["name"] for p in data["packages"]}
members = set(data["workspace_members"])
uses = {names[n["id"]]: {names[d] for d in n["dependencies"]} for n in data["resolve"]["nodes"] if n["id"] in members}
found = set(sys.argv[1:])
while True:
    more = {name for name, used in uses.items() if used & found} - found
    if not more:
        break
    found |= more
print("\n".join(sorted(found)))
' "${OWN[@]}")
        cargo clippy --locked "${BUILT_ON[@]/#/--package=}" --all-targets -- -D warnings
        cargo test --locked "${OWN[@]/#/--package=}"
    elif [[ " ${FILES[*]} " == *" Cargo."* ]]; then
        cargo clippy --locked --workspace --all-targets -- -D warnings
    fi
    for example in ${EXAMPLES[@]+"${EXAMPLES[@]}"}; do
        cargo clippy --manifest-path "examples/$example/Cargo.toml" --locked --target "$TARGET" -- -D warnings
    done
    [[ " ${CRATES[*]-} " != *" rd-browser "* ]] ||
        cargo clippy --manifest-path crates/rd-browser/Cargo.toml --locked --all-targets -- -D warnings
    echo "[TIME] host checks done after ${SECONDS}s"
fi

if ((${#BOOTS[@]} == 0)); then
    echo "[PASS] nothing to boot, finished after ${SECONDS}s"
    exit 0
fi
scripts/build.sh
echo "[TIME] built after ${SECONDS}s"
scripts/boot-all.sh "${BOOTS[@]}"
echo "[TIME] finished after ${SECONDS}s"
