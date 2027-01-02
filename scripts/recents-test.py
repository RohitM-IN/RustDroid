#!/usr/bin/env python3
"""Drives the overview of recent applications: shows it, opens from it, removes from it.
Usage: recents-test.py LOG QMP-SOCKET"""
import sys
import time

import qmp
from qmp import HANDLE, button, command, count, drag, logged, position, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])


def recents(shown):
    """Swipes up from the Home bar, and holds."""
    before = count(f"[RECENTS] shown {shown}")
    position(*HANDLE)
    button(True)
    for at in ((360, 1250), (360, 1000)):
        time.sleep(0.1)
        position(*at)
    time.sleep(0.8)
    button(False)
    wait_for("the overview", lambda: count(f"[RECENTS] shown {shown}") > before)
    time.sleep(1.5)


wait_for("the system", logged("[BOOT] Successful"))
time.sleep(3)
tap(117, 764, "[APPS] opened com.rustdroid.calculator")
time.sleep(1.5)
tap(*HANDLE, "[APPS] home")
time.sleep(1)
tap(114, 1258, "[APPS] opened settings")
time.sleep(1.5)

# A quick swipe goes home, as a tap does.
homes = count("[APPS] home")
drag([HANDLE, (360, 1200), (360, 1000)])
wait_for("the home screen", lambda: count("[APPS] home") > homes)
time.sleep(1)
if count("[RECENTS] shown"):
    qmp.fail("a quick swipe showed the recent applications")
tap(114, 1258, "[APPS] opened settings")
time.sleep(1.5)

recents(2)
save("recents")
# Along the row to the older one, and into it.
drag([(220, 700), (400, 700), (620, 700)])
time.sleep(1)
save("recents-older")
tap(360, 700, "[APPS] opened com.rustdroid.calculator")
wait_for("the overview to close", logged("[RECENTS] closed"))
time.sleep(1.5)

# The one used last is now in the middle. Swiped up, it is gone.
recents(2)
drag([(360, 900), (360, 600), (360, 200)])
wait_for("it to be removed", logged("[RECENTS] removed com.rustdroid.calculator"))
time.sleep(1)
save("recents-removed")
tap(360, 1316, "[RECENTS] cleared")
time.sleep(1)
recents(0)
save("recents-empty")
tap(*HANDLE, "[APPS] home")
print("[PASS] recent applications are shown, opened and removed")
command("quit")
