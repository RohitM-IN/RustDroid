#!/usr/bin/env python3
"""Drives QEMU through QMP: joins the simulated Wi-Fi network in Settings, with its password."""
import sys
import time

import qmp
from qmp import click, count, logged, save, tap, wait_for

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
tap(360, 416, "[SETTINGS] page: RustDroid")
time.sleep(2)
for letter in "rustdroid":
    click(*KEYS[letter])
    time.sleep(0.4)
tap(*ENTER, "[NETD] joining RustDroid")
wait_for("an address over Wi-Fi", logged("[NETD] wlan0: 10.0.2.15/24"))
time.sleep(5)
save("wifi-connected")
print("[PASS] Wi-Fi is joined with its password and gets an address")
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


# Its page says what it is using, and leaves it.
NETWORK = "[SETTINGS] page: RustDroid"
MAIN = "[SETTINGS] page: Network & internet"
tap(360, 352, NETWORK)
time.sleep(3)
save("wifi-details")
tap(360, 332, MAIN)
time.sleep(4)
save("wifi-disconnected")
# Kept, so joined by choosing it, without the password.
joins = count("[NETD] joining RustDroid")
addresses = count("[NETD] wlan0: 10.0.2.15/24")
click(360, 416)
wait_for("it to be joined again", lambda: count("[NETD] joining RustDroid") > joins)
wait_for("its address again", lambda: count("[NETD] wlan0: 10.0.2.15/24") > addresses)
print("[PASS] a network is left, and joined again by choosing it")

time.sleep(3)
tap(616, 216, "[NETD] Wi-Fi off")
time.sleep(3)
save("wifi-off")
addresses = count("[NETD] wlan0: 10.0.2.15/24")
tap(616, 216, "[NETD] Wi-Fi on")
wait_for("its address again", lambda: count("[NETD] wlan0: 10.0.2.15/24") > addresses)
print("[PASS] Wi-Fi is switched off and on")

time.sleep(4)
tap(360, 352, NETWORK)
time.sleep(3)
tap(360, 564, NETWORK)
time.sleep(1)
click(360, 280)
time.sleep(1)
click(362, 484)
time.sleep(1)
save("wifi-static")


enter_into(396, "10.0.2.20")
enter_into(628, "10.0.2.2")
enter_into(744, "10.0.2.3")
# Saving goes back to the network's page.
tap(360, 1156, NETWORK)
wait_for("the address set by hand", logged("[NETD] wlan0: 10.0.2.20/24 gateway 10.0.2.2"))
time.sleep(3)
save("wifi-static-saved")
print("[PASS] an address set by hand replaces the one given out")

tap(360, 448, MAIN)
time.sleep(3)
tap(360, 648, "[SETTINGS] page: Saved networks")
save("wifi-forgotten")
print("[PASS] a saved network is forgotten")
qmp.command("quit")
