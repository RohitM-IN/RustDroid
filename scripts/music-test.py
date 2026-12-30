#!/usr/bin/env python3
"""Drives QEMU through QMP: opens Music, plays a track and works its controls by touch."""
import sys
import time

import qmp
from qmp import count, drag, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])

wait_for("the home screen", logged("[LAUNCHER] shown"))
# Everything has started, and the logo has left.
wait_for("the system to be ready", logged("[BOOT] Successful"))
time.sleep(2)
save("music-home")
tap(117, 954, "[APPS] opened com.rustdroid.music")
wait_for("the list", logged("[MUSIC] 2 tracks"))
# The second track has its own cover art, the first none.
wait_for("its cover art", logged("[MUSIC] cover of Zebra"))
time.sleep(1)
save("music")
tap(360, 496, "[MUSIC] play 1: true")
time.sleep(1.5)
save("music-mini")
# The small player opens the full one.
tap(280, 1278, "[MUSIC] opened the player")
time.sleep(1)
save("music-playing")
tap(360, 1084, "[MUSIC] paused: true")
time.sleep(0.5)
save("music-paused")
tap(360, 1084, "[MUSIC] paused: false")
# The volume follows the finger, not only where it is lifted.
before = count("[MUSIC] volume")
drag([(456, 1250), (360, 1250), (260, 1250), (170, 1250), (330, 1250), (500, 1250)])
wait_for("the volume to follow", lambda: count("[MUSIC] volume") >= before + 4)
time.sleep(1)
# A finger put down on the slider and drawn along it.
before = count("[MUSIC] seek")
drag([(100, 900), (300, 900), (630, 900)])
wait_for("the slider to move the song", lambda: count("[MUSIC] seek") > before)
# Near the end of the song, the next follows by itself, and then the first again.
tap(496, 1084, "[MUSIC] play 2: true")
wait_for("the next track by itself", lambda: count("[MUSIC] play 1: true") >= 2)
time.sleep(1)
save("music-next")
print("[PASS] music plays, pauses and moves on")
qmp.command("quit")
