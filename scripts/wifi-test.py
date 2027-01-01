#!/usr/bin/env python3
"""Drives QEMU through QMP: joins the simulated Wi-Fi network in Settings, with its password."""
import sys
import time

import qmp
from qmp import click, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])

# The letters of the password on the system's keyboard, and enter.
KEYS = {"r": (254, 1025), "u": (464, 1025), "s": (149, 1121), "t": (324, 1025),
        "d": (219, 1121), "o": (604, 1025), "i": (534, 1025)}
ENTER = (652, 1312)

time.sleep(3)
tap(114, 1258, "[SETTINGS] opened")
time.sleep(1)
tap(360, 216, "[SETTINGS] page: Network & internet")
# The first look for networks starts when they are first asked for; the page reads again.
time.sleep(8)
save("wifi-networks")
tap(360, 280, "[SETTINGS] page: RustDroid")
time.sleep(2)
for letter in "rustdroid":
    click(*KEYS[letter])
    time.sleep(0.4)
tap(*ENTER, "[NETD] joining RustDroid")
wait_for("an address over Wi-Fi", logged("[NETD] wlan0: 10.0.2.15/24"))
time.sleep(5)
save("wifi-connected")
print("[PASS] Wi-Fi is joined with its password and gets an address")
qmp.command("quit")
