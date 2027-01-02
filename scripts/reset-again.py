#!/usr/bin/env python3
"""The boot after a factory reset: the light theme chosen before it is gone.
Usage: reset-again.py LOG QMP-SOCKET"""
import sys
import time

import qmp
from qmp import command, logged, pixel, save, screenshot, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
wait_for("the home screen", logged("[LAUNCHER] shown"))
wait_for("the system to be ready", logged("[BOOT] Successful"))
if not logged("[BOOT] Data erased")():
    qmp.fail("the data partition was not erased")
time.sleep(3)
save("setup-welcome")
# Setup, as on a new device: each step passed by but the country.
wait_for("setup", logged("[SETTINGS] page: Welcome"))
time.sleep(1.5)
tap(360, 396, "[SETUP] step: Country or region")
time.sleep(1.5)
save("setup-country")
tap(360, 916, "[SETUP] region = India")
time.sleep(1.5)
save("setup-wifi")
tap(360, 352, "[SETUP] step: Date & time")
time.sleep(1.5)
# A page opened from a step comes back to it.
tap(360, 216, "[SETTINGS] page: Date & time")
time.sleep(1.5)
tap(96, 96, "[SETTINGS] page: ")
time.sleep(1.5)
tap(360, 352, "[SETUP] step: Screen lock")
time.sleep(1.5)
save("setup-lock")
tap(360, 352, "[SETUP] done")
time.sleep(2)
save("setup-over")
# Dark again, as on a new device.
if pixel(screenshot()[2], 360, 24) != b"\0\0\0":
    qmp.fail("the theme chosen before the reset is still there")
print("[PASS] a factory reset erases what was on the device")
command("quit")
