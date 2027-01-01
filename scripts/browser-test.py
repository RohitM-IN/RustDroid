#!/usr/bin/env python3
"""Drives QEMU through QMP: browses the pages that come with the browser, and its tabs."""
import sys
import time

import qmp
from qmp import HANDLE, click, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
wait_for("the system to be ready", logged("[BOOT] Successful"))
time.sleep(3)

tap(279, 954, "[APPS] opened browser")
wait_for("the start page", logged("[BROWSER] loaded Start"))
time.sleep(3)
save("browser-start")
# The search box, a name typed on the keyboard, and enter.
tap(360, 452, "[BROWSER] typing")
time.sleep(2)
for key in ((219, 1120), (184, 1024), (569, 1216), (604, 1024)):
    time.sleep(0.6)
    click(*key)
time.sleep(1)
tap(651, 1308, "[BROWSER] loaded Demo")
time.sleep(3)
# A button the page's own script answers.
click(152, 712)
time.sleep(2)
save("browser-demo")
# The three dots, put away again by a tap elsewhere.
tap(656, 94, "[BROWSER] menu")
save("browser-menu")
click(100, 900)
time.sleep(1)
tap(630, 1316, "[BROWSER] tab list")
tap(360, 1288, "[BROWSER] tabs: 2")
time.sleep(3)
tap(630, 1316, "[BROWSER] tab list")
time.sleep(1)
save("browser-tabs")
# The cross of the second tab.
tap(664, 172, "[BROWSER] tabs: 1")
time.sleep(1)
tap(360, 1288, "[BROWSER] tabs: 2")
time.sleep(3)
tap(612, 1316, "[BROWSER] tab list")
tap(656, 94, "[BROWSER] menu")
save("browser-tabs-menu")
tap(456, 196, "[BROWSER] tabs: 1")
time.sleep(1)
tap(*HANDLE, "[APPS] home")

print("[PASS] browser")
qmp.command("quit")
