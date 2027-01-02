#!/usr/bin/env bash
# Acceptance boot tests. Usage: test-qemu.sh [restart|shutdown|soak]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

MODE="${1:-restart}"
EXPECTED=124 # RustDroid runs until killed, so a timeout is the pass.
case $MODE in
    restart)  DURATION=60;  ARGS=(--test restart) ;;
    shutdown) DURATION=90;  ARGS=(--test shutdown); EXPECTED=0 ;;
    soak)     DURATION=600; ARGS=() ;;
    hardware-*) DURATION=600; ARGS=(--test hardware); EXPECTED=0 ;;
    # Its five parts, each on a machine of its own, side by side.
    hardware) printf "%s\n" look permissions apps system background | xargs -P 5 -I{} "scripts/test-qemu.sh" hardware-{}; exit ;;
    persist)  DURATION=90;  ARGS=(--test persist); EXPECTED=0 ;;
    sdk)      DURATION=300; ARGS=(--test sdk); EXPECTED=0 ;;
    gallery)  DURATION=300; ARGS=(--test sdk); EXPECTED=0 ;;
    music)    DURATION=150; ARGS=(); EXPECTED=0 ;;
    touch)    DURATION=150; ARGS=(); EXPECTED=0 ;;
    lock)     DURATION=150; ARGS=(); EXPECTED=0 ;;
    wifi)     DURATION=360; ARGS=(); EXPECTED=0; export RD_WIFI=1 ;;
    browser)  DURATION=200; ARGS=(); EXPECTED=0 ;;
    time)     DURATION=60; ARGS=(); export RD_NTP=10.0.2.2:12300 ;;
    download) DURATION=150; ARGS=(); EXPECTED=0 ;;
    bridge)   DURATION=200; ARGS=(); EXPECTED=0 ;;
    recents)  DURATION=150; ARGS=(); EXPECTED=0 ;;
    reset)    DURATION=150; ARGS=(); EXPECTED=0 ;;
audio)    DURATION=90;  ARGS=(--test audio); EXPECTED=0 ;;
    *) echo "usage: $0 [restart|shutdown|persist|hardware[-part]|sdk|gallery|audio|browser|music|touch|lock|wifi|time|download|bridge|recents|reset|soak]"; exit 2 ;;
esac
LOG="dist/qemu-$MODE.log"
export RD_CONTROL="dist/qemu-$MODE.control"

# Tests depend on nothing outside the machine.
export RD_RESTRICT=on
# The theme store is a server on this computer, which a restricted guest cannot reach.
if [[ $MODE == hardware-look ]]; then
    export RD_RESTRICT=off
    scripts/theme-server.sh >"dist/theme-server.log" 2>&1 &
    trap "kill $! 2>/dev/null" EXIT
    # It packs the theme apps first, which may mean compiling the packer.
    for ((waited = 0; waited < 600; waited++)); do
        grep -q "serving on port" dist/theme-server.log && break
        sleep 1
    done
fi
# The time server is on this computer too.
if [[ $MODE == time ]]; then
    export RD_RESTRICT=off
    scripts/ntp-server.py 12300 400 >"dist/ntp-server.log" 2>&1 &
    trap "kill $! 2>/dev/null" EXIT
fi
# So is the web server of the download test.
if [[ $MODE == download ]]; then
    export RD_RESTRICT=off
    scripts/download-server.py 8089 >"dist/download-server.log" 2>&1 &
    trap "kill $! 2>/dev/null" EXIT
fi
# The developer tool test builds the tool, and an application for it to install.
if [[ $MODE == bridge ]]; then
    export RDB_DEVICE=/tmp/rd-debug-test-bridge.sock RD_APP=dist/bridge.rdpkg
    cargo build -q --release --locked -p rd-debug --bin rdb
    RD_PACKAGE=$RD_APP RD_KEY="$(mktemp -u)" scripts/app.sh examples/tally >dist/bridge-app.log 2>&1
    export RDB=${CARGO_TARGET_DIR:-target}/release/rdb
    # And one that gives up, to have a crash to report.
    export RD_CRASH=dist/crash.rdpkg
    RD_PACKAGE=$RD_CRASH RD_KEY="$(mktemp -u)" scripts/app.sh examples/crash >>dist/bridge-app.log 2>&1
fi
export RD_SETUP=skip
export RD_BROWSER_DISK=none
[[ $MODE == browser ]] && RD_BROWSER_DISK=dist/rustdroid-browser.img
[[ $MODE != browser || -f $RD_BROWSER_DISK ]] || { echo "[FAIL] No browser: run scripts/build.sh"; exit 1; }

# Each test starts from an empty data partition of its own.
export RD_DATA_DISK="dist/test-$MODE.img"
rm -f "$RD_DATA_DISK"
export RD_SD_DISK="dist/test-$MODE-sdcard.img"
rm -f "$RD_SD_DISK"
export RD_SD_FILES="dist/test-card-$MODE"
mkdir -p "$RD_SD_FILES/Photos"
echo "from the card" >"$RD_SD_FILES/Photos/hello.txt"
# A theme to import, and an icon pack that draws too little to be installed.
if [[ $MODE == hardware-look ]]; then
    sed 's/^name = .*/name = "Minty"/' themes/store/lagoon.rdtheme >"$RD_SD_FILES/minty.rdtheme"
    printf 'name = "Half"\nauthor = "x"\n[icons.symbols]\nmusic = [{ dot = [0, 0, 20] }]\n' \
        >"$RD_SD_FILES/half.rdtheme"
fi

# A card with a picture too, for the sample application to show.
if [[ $MODE == sdk ]]; then
    python3 -c 'import struct, sys, zlib
chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
rows = (b"\0" + bytes(range(0, 240)) * 3) * 240
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 720, 240, 8, 0, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
' "$RD_SD_FILES/Photos/bars.png"
fi

# A card of its own with a 440 Hz tone, two seconds or, to be worked on screen, a minute, and a recording of what is played.
if [[ $MODE == audio || $MODE == music ]]; then
    export RD_SD_FILES="dist/test-card-$MODE" RD_AUDIO_OUT="dist/test-$MODE.wav"
    rm -f "$RD_AUDIO_OUT"
    mkdir -p "$RD_SD_FILES/Music"
    python3 -c 'import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as w:
    w.setparams((1, 2, 44100, 0, "NONE", ""))
    frames = 44100 * int(sys.argv[2])
    w.writeframes(b"".join(struct.pack("<h", int(12000 * math.sin(2 * math.pi * 440 * i / 44100))) for i in range(frames)))
' "$RD_SD_FILES/Music/tone.wav" "$([[ $MODE == music ]] && echo 60 || echo 2)"
    # A second, shorter track for the Music application to move on to.
    [[ $MODE == music ]] && python3 -c 'import struct, sys, zlib
chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
rows = b"".join(b"\0" + b"".join(
    bytes((0x2f, 0xc4, 0xb2) if (x // 50 + y // 50) % 2 else (0x14, 0x22, 0x3a)) for x in range(200)) for y in range(200))
png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 200, 200, 8, 2, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
frame = lambda name, body: name + struct.pack(">I", len(body)) + b"\0\0" + body
tags = frame(b"TIT2", b"\0Zebra") + frame(b"TPE1", b"\0Stripes") + frame(b"APIC", b"\0image/png\0\x03\0" + png)
size = bytes(len(tags) >> shift & 0x7f for shift in (21, 14, 7, 0))
# Silent MPEG-1 layer III frames, half a second in all.
sound = (b"\xff\xfb\x90\x00" + bytes(413)) * 20
open(sys.argv[1], "wb").write(b"ID3\x03\0\0" + size + tags + sound)
' "$RD_SD_FILES/Music/zebra.mp3"
    true
fi

# A package on the card, to be installed from Settings.
if [[ $MODE == gallery ]]; then
    RD_PACKAGE="$RD_SD_FILES/tally.rdpkg" RD_KEY="$(mktemp -u)" scripts/app.sh examples/tally >dist/gallery-app.log 2>&1
fi

fail() { echo "[FAIL] $1"; tail -n 60 "$LOG"; exit 1; }
count() { grep -Fc -- "$1" "$LOG" || true; }
starts() { count "[SUPERVISOR] Started $1 "; }

# A card holding only a blue picture with a red square in its middle.
if [[ $MODE == touch ]]; then
    export RD_SD_FILES=dist/test-card-pinch
    mkdir -p "$RD_SD_FILES"
    python3 -c 'import struct, sys, zlib
chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
pixel = lambda x, y: b"\xff\0\0" if 50 <= x < 150 and 50 <= y < 150 else b"\0\0\xff"
rows = b"".join(b"\0" + b"".join(pixel(x, y) for x in range(200)) for y in range(200))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 200, 200, 8, 2, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
' "$RD_SD_FILES/picture.png"
fi

echo "[TEST] $MODE: running QEMU for up to ${DURATION}s"
STATUS=0
if [[ $MODE == hardware-* || $MODE == sdk || $MODE == gallery || $MODE == download || $MODE == bridge || $MODE == recents || $MODE == reset || $MODE == music || $MODE == touch || $MODE == browser || $MODE == lock || $MODE == wifi ]]; then
    export RD_QMP="unix:/tmp/rd-qmp-$MODE,server,nowait"
    rm -f "$LOG"
    BOOT=(scripts/qemu.sh)
    # Builds the sample application first, and boots with it installed. A key for this run only.
    [[ $MODE == sdk ]] && BOOT=(env RD_KEY="$(mktemp -u)" scripts/app.sh examples/tally run)
    [[ $MODE == gallery ]] && BOOT=(env RD_KEY="$(mktemp -u)" scripts/app.sh examples/gallery run)
    [[ $MODE == download ]] && BOOT=(env RD_KEY="$(mktemp -u)" scripts/app.sh examples/download run)
    timeout "$DURATION" "${BOOT[@]}" "${ARGS[@]}" </dev/null >"$LOG" 2>&1 &
    QEMU=$!
    "scripts/$MODE-test.py" "$LOG" "/tmp/rd-qmp-$MODE" || { kill "$QEMU"; fail "$MODE"; }
    wait "$QEMU" || STATUS=$?
    # A second boot on the same disk: the network kept is joined with nothing touched.
    # The reset restarts the device, and this is the boot that follows.
    if [[ $MODE == reset ]] && ((STATUS == 0)); then
        cp "$LOG" dist/qemu-reset-first.log
        rm -f "$LOG"
        # As a new device: setup is gone through.
        RD_SETUP=run timeout "$DURATION" scripts/qemu.sh </dev/null >"$LOG" 2>&1 &
        QEMU=$!
        scripts/reset-again.py "$LOG" "/tmp/rd-qmp-$MODE" || { kill "$QEMU"; fail "$MODE after restart"; }
        wait "$QEMU" || STATUS=$?
    fi
    if [[ $MODE == wifi ]] && ((STATUS == 0)); then
        cp "$LOG" dist/qemu-wifi-first.log
        rm -f "$LOG"
        timeout "$DURATION" scripts/qemu.sh </dev/null >"$LOG" 2>&1 &
        QEMU=$!
        scripts/wifi-again.py "$LOG" "/tmp/rd-qmp-$MODE" || { kill "$QEMU"; fail "$MODE after a restart"; }
        wait "$QEMU" || STATUS=$?
    fi
else
    timeout "$DURATION" scripts/qemu.sh "${ARGS[@]}" </dev/null >"$LOG" 2>&1 || STATUS=$?
fi

if [[ $MODE == persist ]]; then
    ((STATUS == 0)) || fail "first boot ended with status $STATUS"
    (($(count "[PROBE] boot.count = 1") == 1)) || fail "first boot did not count"
    (($(count "[PROBE] packages: installed version 1 as uid 10107") == 1)) || fail "package not installed"
    STATUS=0
    timeout "$DURATION" scripts/qemu.sh "${ARGS[@]}" </dev/null >"$LOG" 2>&1 || STATUS=$?
fi

((STATUS == EXPECTED)) || fail "QEMU exit status $STATUS, expected $EXPECTED"
(($(count "Kernel panic") == 0)) || fail "kernel panic"
(($(count "[ERROR]") == 0)) || fail "init reported an error"
(($(count "[BOOT] Filesystem initialized") == 1)) || fail "filesystems not mounted"
(($(count "[READY] RustDroid is operational") == 1)) || fail "never became ready"
(($(count "[PROBE] ok #1:") >= 1)) || fail "services could not call each other"
(($(count "hello, probe; os=RustDroid; events=1") >= 1)) || fail "unexpected replies"
(($(count "[LOG] Info") >= 1)) || fail "nothing reached the log service"
(($(count "[APP-PROBE] allowed [], surfaces 2, connections 8") >= 1)) || fail "an application was not held back"
(($(count "[BOOT] Data partition mounted") == 1)) || fail "data partition not mounted"
(($(count "[BOOT] SD card mounted") == 1)) || fail "SD card not mounted"
# With simulated Wi-Fi the wired port belongs to the router; the test joins and gets the address.
LINK=eth0
[[ $MODE == wifi ]] && LINK=wlan0
(($(count "[NETD] $LINK: 10.0.2.15/24") >= 1)) || fail "no address from the network"
(($(count "uid 901)") >= 1)) || fail "services not unprivileged"

# These run long enough for the boot to be judged; the others power off first.
if [[ $MODE == restart || $MODE == hardware-* || $MODE == sdk || $MODE == gallery || $MODE == download || $MODE == bridge || $MODE == recents || $MODE == reset || $MODE == music || $MODE == touch || $MODE == browser || $MODE == wifi || $MODE == soak ]]; then
    (($(count "[BOOT] Successful") == 1)) || fail "the boot did not succeed"
    grep -Fq '"event":"boot_success"' "$RD_CONTROL" || fail "the host was not told"
fi

# Every service of the image; each has a file named after it.
mapfile -t SERVICES < <(cd board/qemu-x86_64/rootfs-overlay/etc/rustdroid/services && ls *.toml | sed 's/\.toml$//')
case $MODE in
    time)
        # The server is 400 days, 34 560 000 seconds, ahead of this computer.
        grep -Eq "\[TIME\] clock set from the network, moved 345[0-9]{5} s" "$LOG" || fail "the clock was not set"
        ;;
    restart)
        (($(starts rd-hello-service) >= 2)) || fail "hello service was not restarted"
        (($(starts rd-servicemanager) >= 2)) || fail "service manager was not restarted"
        awk '/\[SUPERVISOR\] rd-servicemanager exited/ { died = 1 }
             died && /\[PROBE\] ok/ { recovered = 1 }
             END { exit !recovered }' "$LOG" || fail "no calls succeeded after the manager died"
        ;;
    shutdown)
        (($(count "[SHUTDOWN] PowerOff") == 1)) || fail "init did not power off"
        (($(count "[SUPERVISOR] Killing") == 0)) || fail "a service ignored SIGTERM"
        ;;
    hardware-*)
        # The probe starts its list again if a service is not up yet, so a line may come twice.
        (($(count "[PROBE] network: eth0 lo") >= 1)) || fail "network interfaces not listed"
        (($(count "[PROBE] storage /data:") >= 1)) || fail "data volume not reported"
        ;;
    persist)
        (($(count "[PROBE] boot.count = 2") == 1)) || fail "configuration was not kept"
    (($(count "[PROBE] log of the boot before kept: true") == 1)) || fail "logs were not kept"
        (($(count "[PROBE] packages: kept version 1 as uid 10107") == 1)) || fail "package was not kept"
        (($(count "[PROBE] packages: updated to 2, downgrade refused true, stranger refused true, 0 left") == 1)) ||
            fail "package update or removal"
        ;;
    audio)
        (($(count "[AUDIO] cannot") == 0)) || fail "the audio service reported an error"
        grep -Eq "\[PROBE\] audio: paused true, finished true, at 2000 of 2000 ms" "$LOG" || fail "playback"
        grep -Fq "[PROBE] audio focus: rang true, resumed true" "$LOG" || fail "audio focus"
        # Six seconds of 440 Hz at the default volume, however the pauses divide it: the tone,
        # then the tone again with itself rung over the middle of it.
        python3 -c 'import array, sys, wave
with wave.open(sys.argv[1], "rb") as w:
    rate, samples = w.getframerate(), array.array("h", w.readframes(w.getnframes()))[::w.getnchannels()]
loud = [i for i, s in enumerate(samples) if abs(s) > 2000]
rises = sum(1 for a, b in zip(samples, samples[1:]) if a < 0 <= b)
peak = max(map(abs, samples), default=0)
seconds = len(loud) / rate
print(f"[TEST] recorded {seconds:.2f} s loud, {rises} cycles, peak {peak}")
sys.exit(not (4.6 < seconds < 5.5 and 2450 < rises < 2850 and 7500 < peak < 9000))
' "$RD_AUDIO_OUT" || fail "what was recorded is not the tone"
        ;;
    soak)
        for service in "${SERVICES[@]}"; do
            (($(starts "$service") == 1)) || fail "$service restarted"
        done
        (($(count "[PROBE] ok") >= 200)) || fail "calls stopped succeeding"
        (($(count "[PROBE] waiting") <= 5)) || fail "calls failed repeatedly"
        (($(count "[LAUNCHER] shown") == 1)) || fail "launcher"
        ;;
esac
# The disks were only for this run; after a failure they are left to look at.
rm -f "$RD_DATA_DISK"{,.lock} "$RD_SD_DISK" "$RD_SD_DISK".{lock,sync.json}
echo "[PASS] $MODE"
