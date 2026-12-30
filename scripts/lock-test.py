#!/usr/bin/env python3
"""Drives QEMU through QMP: sets a PIN in Settings, locks, and unlocks with it."""
import sys
import time

import qmp
from qmp import click, count, drag, fail, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])

# The number keys of the system's keyboard, and of the lock screen's keypad.
KEYBOARD = {"2": (269, 1024), "4": (90, 1120), "6": (450, 1120), "8": (269, 1216)}
KEYPAD = {"1": (140, 840), "2": (360, 840), "4": (140, 980), "6": (580, 980), "8": (360, 1120)}
ENTER, OK = (630, 1312), (580, 1260)


def press(keys, digits):
    for digit in digits:
        click(*keys[digit])
        time.sleep(0.4)


time.sleep(3)
tap(114, 1258, "[SETTINGS] opened")
time.sleep(1)
tap(360, 604, "[SETTINGS] page: Permission manager")
time.sleep(1)
tap(360, 531, "[SETTINGS] page: Screen lock")
time.sleep(1)
# Set a PIN, typed twice.
click(360, 216)
time.sleep(2)
press(KEYBOARD, "2468")
click(*ENTER)
time.sleep(1)
press(KEYBOARD, "2468")
tap(*ENTER, "[SETTINGS] PIN: Done")
time.sleep(1.5)
save("lock-set")

# Lock from the panel. Swiping no longer unlocks by itself.
drag([(360, 20), (360, 700)])
wait_for("the panel", logged("[BAR] panel opened"))
time.sleep(1)
tap(603, 930, "[LOCK] locked")
time.sleep(1)
unlocked = count("[LOCK] unlocked")
drag([(360, 1200), (360, 300)])
time.sleep(1.5)
if count("[LOCK] unlocked") != unlocked:
    fail("a swipe unlocked a device that has a PIN")
press(KEYPAD, "1111")
tap(*OK, "[LOCK] PIN refused")
time.sleep(1)
save("lock-wrong")
if count("[LOCK] unlocked") != unlocked:
    fail("a wrong PIN unlocked")
press(KEYPAD, "2468")
tap(*OK, "[LOCK] unlocked")
time.sleep(1)
save("lock-after")
print("[PASS] a PIN is set, and unlocking asks for it")
qmp.command("quit")
