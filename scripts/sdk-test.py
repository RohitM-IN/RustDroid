#!/usr/bin/env python3
"""Opens the sample application, built outside the workspace and installed, and uses it."""
import sys
import time

import qmp
from qmp import HANDLE, button, command, count, logged, position, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
if not logged("[PACKAGES] installed com.example.tally 1")():
    qmp.fail("the sample application was not installed")

# Second on the home screen, after Settings. The launcher can appear before installation has
# finished, so wait for the icon: a spot on it in its icon's colour.
wait_for("the application's icon",
         lambda: qmp.pixel(qmp.screenshot()[2], 232, 1258) == bytes.fromhex("d95b35"))
tap(278, 1258, "[TALLY] opened")
tap(360, 620, "[TALLY] count 1")
tap(360, 620, "[TALLY] count 2")
tap(360, 1144, "[DIALOG] asking com.example.tally storage-info")
# The dialog ignores taps for a moment after it appears; "Allow always".
tap(360, 938, "[TALLY] room")
tap(360, 1300, "[TALLY] pictures 1, thumbnail true")
save("tally")
tap(*HANDLE, "[APPS] home")
# What it counted is still there when it comes back.
tap(278, 1258, "[APPS] ")
tap(360, 620, "[TALLY] count 3")
if count("[TALLY] opened") != 1:
    qmp.fail("the application did not stay running")

# Holding its icon offers to uninstall it, which its page in Settings does.
tap(*HANDLE, "[APPS] home")
time.sleep(1)
position(278, 1258)
button(True)
wait_for("the menu", logged("[LAUNCHER] menu for com.example.tally"))
button(False)
save("launcher-uninstall")
tap(360, 864, "[SETTINGS] page: Tally")
tap(360, 332, "[SETTINGS] uninstalled com.example.tally")
print("[PASS] the sample application installs, runs and uninstalls")
command("quit")
