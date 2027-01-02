#!/usr/bin/env python3
"""The boot after a factory reset: the light theme chosen before it is gone.
Usage: reset-again.py LOG QMP-SOCKET"""
import sys
import time

import qmp
from qmp import command, logged, pixel, save, screenshot, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
wait_for("the home screen", logged("[LAUNCHER] shown"))
wait_for("the system to be ready", logged("[BOOT] Successful"))
if not logged("[BOOT] Data erased")():
    qmp.fail("the data partition was not erased")
time.sleep(3)
save("reset-home")
# Dark again, as on a new device.
if pixel(screenshot()[2], 360, 24) != b"\0\0\0":
    qmp.fail("the theme chosen before the reset is still there")
print("[PASS] a factory reset erases what was on the device")
command("quit")
