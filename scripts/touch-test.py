#!/usr/bin/env python3
"""Drives QEMU's touch screen through QMP: opens a picture in Files and pinches it."""
import sys
import time

import qmp
from qmp import count, fail, logged, save, screenshot, shows, wait_for

qmp.connect(sys.argv[1], sys.argv[2])

RED, BLUE = bytes.fromhex("ff0000"), bytes.fromhex("0000ff")
# Inside the picture when it just fits, but outside its red middle.
BESIDE = (60, 696)

wait_for("the home screen", logged("[LAUNCHER] shown"))
wait_for("the system to be ready", logged("[BOOT] Successful"))
time.sleep(2)


def tap(x, y, expected):
    """A finger down and up again, then the line that shows it had its effect."""
    before = count(expected)
    time.sleep(0.7)
    qmp.fingers("begin", {0: (x, y)})
    qmp.fingers("end", {0: (x, y)})
    wait_for(expected, lambda: count(expected) > before)


def pinch(start, end):
    """Two fingers, side by side on the middle of the picture, `start` then `end` pixels apart."""
    at = lambda apart: {0: (360 - apart // 2, 696), 1: (360 + apart // 2, 696)}
    qmp.fingers("begin", at(start))
    for step in range(1, 9):
        time.sleep(0.1)
        qmp.fingers("update", at(start + (end - start) * step // 8))
    time.sleep(0.3)
    qmp.fingers("end", at(end))


tap(441, 764, "[APPS] opened com.rustdroid.files")
time.sleep(1.5)
tap(360, 864, "[FILES] place: SD card")
# Its tile shows a thumbnail from the media service.
wait_for("the thumbnail", logged("[FILES] thumbnail of picture.png"))
save("touch-thumbnail")
tap(192, 400, "[FILES] opened picture.png")
wait_for("the picture", shows({(360, 696): RED, BESIDE: BLUE}))
save("touch-picture")
pinch(120, 480)
wait_for("the picture to be zoomed by two fingers", shows({BESIDE: RED}))
save("touch-zoomed")
pinch(480, 80)
wait_for("the picture to fit again", shows({(360, 696): RED, BESIDE: BLUE}))
# The status bar is pulled down for the panel, which is pushed back up.
qmp.drag([(360, 20), (360, 400)])
wait_for("the panel", logged("[BAR] panel opened"))
time.sleep(1)
save("panel")
qmp.drag([(360, 900), (360, 300)])
wait_for("the panel to close", logged("[BAR] panel closed"))

print("[PASS] touch")
qmp.command("quit")
