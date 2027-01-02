#!/usr/bin/env python3
"""Drives the download example: one file whose connection drops, and one stopped by the user.
Usage: download-test.py LOG QMP-SOCKET"""
import sys
import time

import qmp
from qmp import HANDLE, command, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
wait_for("the application", logged("[PACKAGES] installed com.example.download 1"))
# The launcher can appear before installation has finished.
time.sleep(6)
tap(232, 1258, "[FETCHER] opened")
time.sleep(1)
tap(360, 460, "[FETCHER] dropped.bin taken true")
# Left at once: finished with the application off screen, it pops up.
tap(*HANDLE, "[APPS] home")
# The connection is cut half way, and the rest is asked for a little later.
wait_for("the download to be resumed", logged("[DOWNLOAD] resumed dropped.bin at 2097152"))
wait_for("the whole file", logged("[DOWNLOAD] saved dropped.bin (4194304 bytes)"))
wait_for("the pop-up", logged("[BAR] popped up: com.example.download"))
save("pop-up")
# A swipe up puts it away.
qmp.drag([(360, 130), (360, 20)])
wait_for("it to be put away", logged("[BAR] pop-up put away"))
time.sleep(1)
tap(232, 1258, "[APPS] opened com.example.download")
time.sleep(1)
save("download-app")
tap(360, 620, "[FETCHER] slow.bin taken true")
wait_for("it to start", logged("[DOWNLOAD] started slow.bin"))
time.sleep(3)
# It goes on with the application closed, and its notification's cross stops it.
tap(*HANDLE, "[APPS] home")
time.sleep(1)
qmp.drag([(360, 20), (360, 200), (360, 500), (360, 900)])
wait_for("the panel", logged("[BAR] panel opened"))
time.sleep(3)
save("download-notifications")
tap(648, 1080, "[DOWNLOAD] cancelled slow.bin")
time.sleep(1)
save("download-cancelled")
print("[PASS] a download is resumed and saved, and another stopped from its notification")
command("quit")
