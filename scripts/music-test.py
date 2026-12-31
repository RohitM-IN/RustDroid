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
tap(360, 395, "[MUSIC] play 1: true")
time.sleep(1.5)
save("music-mini")
# The button on the small player pauses, and the rest of it opens the page of the song.
tap(504, 1120, "[MUSIC] paused: true")
tap(504, 1120, "[MUSIC] paused: false")
tap(300, 1120, "[MUSIC] opened the player")
time.sleep(1)
save("music-playing")
tap(360, 1264, "[MUSIC] paused: true")
time.sleep(0.5)
save("music-paused")
tap(360, 1264, "[MUSIC] paused: false")
# The volume keys are the system's, which shows how loud it has become.
def key(name, level):
    qmp.command("send-key", keys=[{"type": "qcode", "data": name}])
    wait_for(f"the volume to be {level}", logged(f"[BAR] volume = {level}"))


key("volumedown", 70)
save("music-volume")
key("volumeup", 80)
time.sleep(3)
# A finger put down on the slider and drawn along it moves the song once, as it lifts.
before = count("[MUSIC] seek")
drag([(100, 972), (300, 972), (630, 972)])
wait_for("the slider to move the song", lambda: count("[MUSIC] seek") > before)
time.sleep(1)
if count("[MUSIC] seek") != before + 1:
    qmp.fail("the song was moved more than once")
# Near the end of the song, the next one follows and ends, and the first comes back.
before = count("[MUSIC] play 1:")
wait_for("the next song", logged("[MUSIC] play 2: true"))
wait_for("the first again", lambda: count("[MUSIC] play 1:") > before)
time.sleep(1)
save("music-next")
# The cover is swiped to the left for the next song, and down to leave.
before = count("[MUSIC] play 2:")
drag([(500, 380), (200, 380)])
wait_for("a swipe to move on", lambda: count("[MUSIC] play 2:") > before)
time.sleep(1)
drag([(360, 250), (360, 800)])
time.sleep(1)
tap(524, 1283, "[MUSIC] listing folders")
time.sleep(1)
save("music-folders")
tap(360, 395, "[MUSIC] folder ")
time.sleep(1)
save("music-folder")
print("[PASS] Music plays, pauses, moves in a song, goes on to the next and lists folders")
qmp.command("quit")
