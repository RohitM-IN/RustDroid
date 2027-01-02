#!/usr/bin/env bash
# Boots RustDroid on the serial console. Extra arguments are passed to rd-init.
# Exit QEMU with Ctrl+A, then X.
# RD_ARCH=aarch64 boots the ARM64 build, on an emulated ARM64 machine.
# The machine reaches this computer's network; RD_RESTRICT=on cuts it off from all but the
# addresses it is given.
# With RD_VNC=1 the screen is served over VNC on container port 5900; see docs/BUILDING.md.
# With RD_ARGS=FILE the disks are made ready and QEMU's arguments are written to FILE, a line
# each, for QEMU to be run elsewhere (scripts/run.py --native). RD_ACCEL, RD_SCREEN and
# RD_AUDIODEV then say what suits that computer.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

RD_ARCH=${RD_ARCH:-x86_64}
case $RD_ARCH in
    x86_64)
        NAME=rustdroid MACHINE=q35 CPU=max CONSOLE=ttyS0 ACCELS="kvm tcg" ;;
    aarch64)
        NAME=rustdroid-aarch64 MACHINE=virt CPU=cortex-a72 CONSOLE=ttyAMA0 ACCELS=tcg
        [[ $(uname -m) == aarch64 ]] && CPU=max ACCELS="kvm tcg" ;;
    *) echo "RD_ARCH is x86_64 or aarch64, not $RD_ARCH"; exit 2 ;;
esac
KERNEL=${RD_KERNEL:-dist/$NAME-kernel}
INITRAMFS=${RD_INITRAMFS:-dist/$NAME-initramfs.cpio.gz}
[[ -s $KERNEL && -s $INITRAMFS ]] || { echo "Image missing: run scripts/build.sh"; exit 1; }

CMDLINE=${RD_CMDLINE:-console=$CONSOLE rdinit=/usr/bin/rd-init panic=1}
# `RD_WIFI=1` reaches the network over simulated Wi-Fi, through a pretend access point named
# RustDroid with the password rustdroid. It is chosen in Settings, under Network & internet.
if [[ ${RD_WIFI:-0} == 1 ]]; then
    CMDLINE+=" rd.wifi=1 mac80211_hwsim.radios=2"
elif [[ $RD_ARCH == aarch64 ]]; then
    # The x86-64 kernel has this built in.
    CMDLINE+=" mac80211_hwsim.radios=0"
fi
# The time server to ask in place of the public one, as `host:port`.
# A test of anything but setup itself starts past it.
[[ ${RD_SETUP:-} != skip ]] || CMDLINE+=" rd.setup=skip"
[[ -z ${RD_NTP:-} ]] || CMDLINE+=" rd.ntp=$RD_NTP"
(($#)) && CMDLINE+=" -- $*"

# The data partition keeps its contents between boots; delete the file to reset it.
DATA="${RD_DATA_DISK:-dist/$NAME-data.img}"
SIZE="${RD_DATA_SIZE:-1G}"
# Held by QEMU for as long as it runs, so that a disk in use is not resized.
exec 8>"$DATA.lock"
flock -n 8 || { echo "[FAIL] Another VM is using $DATA"; exit 1; }
if [[ ! -f $DATA ]]; then
    truncate -s "$SIZE" "$DATA"
    mkfs.ext4 -q -F -O quota "$DATA"
elif (($(stat -c %s "$DATA") < $(numfmt --from=iec "$SIZE"))); then
    echo "[DATA] Growing $DATA to $SIZE"
    # resize2fs wants a checked file system; 1 means that errors were put right.
    e2fsck -f -p "$DATA" >/dev/null || (($? == 1))
    truncate -s "$SIZE" "$DATA"
    resize2fs "$DATA" >/dev/null 2>&1
fi
# A disk made before storage was limited is given quotas, which applications' limits need.
if ! dumpe2fs -h "$DATA" 2>/dev/null | grep -q '^Filesystem features:.*\bquota\b'; then
    e2fsck -f -p "$DATA" >/dev/null || (($? == 1))
    tune2fs -O quota "$DATA" >/dev/null
fi

# A FAT disk standing in for an SD card, kept up to date with dist/sdcard/ (or `RD_SD_FILES`)
# before each boot; see scripts/sync-card.py. `RD_SD_DISK=none` boots with no card.
CARD="${RD_SD_DISK:-dist/$NAME-sdcard.img}"
CARD_DRIVE=()
if [[ $CARD != none ]]; then
    FILES="${RD_SD_FILES:-dist/sdcard}"
    mkdir -p "$FILES"
    # Held by QEMU for as long as it runs, so that a card in use is not written to.
    exec 9>"$CARD.lock"
    flock -n 9 || { echo "[FAIL] Another VM is using $CARD"; exit 1; }
    if [[ ! -f $CARD ]]; then
        # Room for what is to go on it, and as much again as an empty card has.
        size=$((64 * 1024 + $(du -sk "$FILES" | cut -f1) * 11 / 10))
        mkfs.vfat -C -n SDCARD "$CARD" "$size" >/dev/null
        rm -f "$CARD.sync.json"
    fi
    echo "[CARD] Syncing with $FILES"
    scripts/sync-card.py "$CARD" "$FILES" || echo "[WARN] The card was not fully synced"
    CARD_DRIVE=(-drive "file=$CARD,if=virtio,format=raw")
fi

# What the system reports to the host, such as that the boot succeeded. Written afresh each boot.
CONTROL="${RD_CONTROL:-dist/rustdroid-control.log}"

# The web browser, on a disk of its own that the system reads only. It is found by its serial
# number, and placed after the other disks so that theirs do not move. `RD_BROWSER_DISK=none`
# boots without it.
BROWSER="${RD_BROWSER_DISK:-dist/rustdroid-browser.img}"
# The browser is built for x86-64 only.
[[ $RD_ARCH == x86_64 ]] || BROWSER=none
BROWSER_DRIVE=() MEMORY=1024
if [[ -f $BROWSER ]]; then
    BROWSER_DRIVE=(-drive "file=$BROWSER,if=none,id=browser,format=raw,readonly=on"
        -device virtio-blk-pci,drive=browser,serial=rd-browser,addr=0x10)
    MEMORY=2048
fi

# Sound goes nowhere, or with `RD_AUDIO_OUT` into that WAV file.
AUDIO="none,id=audio"
[[ -n ${RD_AUDIO_OUT:-} ]] && AUDIO="wav,id=audio,path=$RD_AUDIO_OUT"
AUDIO=${RD_AUDIODEV:-$AUDIO}

# The x86-64 machine comes with a keyboard, and with it the volume keys; the ARM64 one does not.
KEYBOARD=()
[[ $RD_ARCH == aarch64 ]] && KEYBOARD=(-device virtio-keyboard-pci)

SCREEN=(-display none)
[[ -n ${RD_SCREEN:-} ]] && read -ra SCREEN <<<"$RD_SCREEN"
# Listens on every interface of the container; publish the port to localhost only.
[[ -n ${RD_VNC:-} ]] && SCREEN+=(-vnc 0.0.0.0:0)

# `RD_QMP` opens a control socket, used by the hardware test.
[[ -n ${RD_QMP:-} ]] && SCREEN+=(-qmp "$RD_QMP")

# The port the developer tool, `rdb`, talks over: `unix:PATH`, `tcp:HOST:PORT` or `none`. Only
# this computer is to reach it. Each data disk has a socket of its own.
DEBUG=()
RD_DEBUG=${RD_DEBUG:-unix:/tmp/rd-debug-$(basename "$DATA" .img).sock}
case $RD_DEBUG in
    none) ;;
    unix:*) DEBUG=(-chardev "socket,id=debug,path=${RD_DEBUG#unix:},server=on,wait=off") ;;
    tcp:*:*) at=${RD_DEBUG#tcp:}
        DEBUG=(-chardev "socket,id=debug,host=${at%:*},port=${at##*:},server=on,wait=off") ;;
    *) echo "RD_DEBUG is unix:PATH, tcp:HOST:PORT or none, not $RD_DEBUG"; exit 2 ;;
esac
((${#DEBUG[@]} == 0)) || DEBUG+=(-device virtserialport,chardev=debug,name=org.rustdroid.debug)

ACCEL=()
for accel in ${RD_ACCEL:-$ACCELS}; do ACCEL+=(-accel "$accel"); done

# The emulated screen is the one the model's profile describes.
model() {
    sed -n "s/^$1 *= *//p" "$(dirname "${BASH_SOURCE[0]}")/../board/qemu-x86_64/device.conf" | tr -d '\r'
}

# The touch screen comes before the tablet: button presses go to whichever started last, and
# those of a mouse belong to the tablet.
ARGS=(-machine "$MACHINE" "${ACCEL[@]}" -cpu "$CPU" -smp 2 -m "${RD_MEMORY:-$MEMORY}"
    -kernel "$KERNEL" -initrd "$INITRAMFS" -append "$CMDLINE"
    -drive "file=$DATA,if=virtio,format=raw" ${CARD_DRIVE[@]+"${CARD_DRIVE[@]}"}
    ${BROWSER_DRIVE[@]+"${BROWSER_DRIVE[@]}"}
    ${KEYBOARD[@]+"${KEYBOARD[@]}"}
    -device virtio-multitouch-pci -device virtio-tablet-pci
    -audiodev "$AUDIO" -device virtio-sound-pci,audiodev=audio
    -device virtio-serial-pci -chardev "file,id=control,path=$CONTROL"
    -device virtserialport,chardev=control,name=org.rustdroid.control
    ${DEBUG[@]+"${DEBUG[@]}"}
    -vga none -device virtio-gpu-pci,xres=$(model screen.width),yres=$(model screen.height) -nic "user,model=virtio-net-pci,restrict=${RD_RESTRICT:-off}"
    "${SCREEN[@]}" -serial stdio -monitor none -no-reboot)

if [[ -n ${RD_ARGS:-} ]]; then
    printf '%s\n' "${ARGS[@]}" >"$RD_ARGS"
    exit 0
fi

# Hardware virtualisation where the host offers it: emulating the processor is ten times slower.
if [[ $ACCELS == *kvm* && ! -w /dev/kvm ]]; then
    echo "[WARN] /dev/kvm is not usable: emulating, which is slow. See docs/BUILDING.md."
fi

exec "qemu-system-$RD_ARCH" "${ARGS[@]}"
