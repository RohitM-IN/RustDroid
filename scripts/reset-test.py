#!/usr/bin/env python3
"""Changes something, then erases the device from Settings, which restarts it.
Usage: reset-test.py LOG QMP-SOCKET"""
import sys
import time

import qmp
from qmp import HANDLE, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
wait_for("the home screen", logged("[LAUNCHER] shown"))
wait_for("the system to be ready", logged("[BOOT] Successful"))
time.sleep(2)

# Something to lose: the light theme.
tap(114, 1258, "[SETTINGS] opened")
tap(360, 720, "[SETTINGS] page: Display")
tap(616, 280, "[SETTINGS] theme = light")
tap(96, 96, "[SETTINGS] page: Settings")
tap(360, 1192, "[SETTINGS] page: About phone")
time.sleep(1)
save("reset-about")
tap(360, 1142, "[SETTINGS] page: Erase all data")
time.sleep(1)
save("reset-erase")
# Asked twice. The device restarts, which ends the virtual one.
time.sleep(1)
qmp.click(360, 512)
time.sleep(1.5)
save("reset-sure")
tap(360, 512, "[APPS] erasing the device")
wait_for("it to restart", logged("[SHUTDOWN] Reboot"))
