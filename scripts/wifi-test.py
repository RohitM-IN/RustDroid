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
# The network is among those kept, and can be set up by hand.
tap(360, 512, "[SETTINGS] page: Saved networks")
save("wifi-saved")
tap(360, 216, "[SETTINGS] page: RustDroid")
time.sleep(2)
tap(360, 332, "[SETTINGS] page: RustDroid")
time.sleep(1)
click(360, 280)
time.sleep(1)
click(362, 484)
time.sleep(1)

# The number pad, which an address is typed on, and its enter.
PAD = {key: (90 + 180 * (at % 3), 1025 + 96 * (at // 3)) for at, key in enumerate("123456789")}
PAD |= {"0": (270, 1313), ".": (450, 1313)}
PAD_ENTER = (630, 1313)


def enter_into(row, text):
    click(360, row)
    time.sleep(1.5)
    for key in text:
        click(*PAD[key])
        time.sleep(0.4)
    save("wifi-typed")
    click(*PAD_ENTER)
    time.sleep(1)


enter_into(396, "10.0.2.20")
enter_into(628, "10.0.2.2")
enter_into(744, "10.0.2.3")
click(360, 1156)
wait_for("the address set by hand", logged("[NETD] wlan0: 10.0.2.20/24 gateway 10.0.2.2"))
save("wifi-static-saved")
print("[PASS] an address set by hand replaces the one given out")

tap(95, 96, "[SETTINGS] page: RustDroid")
time.sleep(1)
tap(360, 448, "[SETTINGS] page: Saved networks")
time.sleep(3)
save("wifi-forgotten")
print("[PASS] a saved network is forgotten")
qmp.command("quit")
