#!/usr/bin/env python3
"""Drives QEMU through QMP after a restart: the network added before it is joined again."""
import sys
import time

import qmp
from qmp import count, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])

wait_for("an address over Wi-Fi", logged("[NETD] wlan0: 10.0.2.15/24"))
if count("[NETD] joining") or count("[NETD] adding"):
    qmp.fail("something was chosen")
time.sleep(3)
tap(114, 1258, "[SETTINGS] opened")
time.sleep(1)
tap(360, 216, "[SETTINGS] page: Network & internet")
time.sleep(5)
save("wifi-after-restart")
# The network joined comes first. It is the hidden one; the other was forgotten.
tap(360, 352, "[SETTINGS] page: attic")
print("[PASS] a saved network is joined again after a restart")
qmp.command("quit")
