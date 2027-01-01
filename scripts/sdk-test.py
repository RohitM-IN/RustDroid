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
# Its manifest asks for the network, which no application has otherwise.
wait_for("a way to the network", logged("[TALLY] network true"))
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

# Work left for later is done although the system has stopped the application by then, and
# without bringing it on screen.
tap(*HANDLE, "[APPS] home")
tap(278, 1258, "[APPS] ")
tap(510, 744, "[TALLY] left work true")
tap(*HANDLE, "[APPS] home")
deadline = time.monotonic() + 90
while not logged("[TALLY] work 1")():
    if time.monotonic() > deadline:
        qmp.fail("the work was not done")
    time.sleep(1)
if count("[TALLY] opened") != 2:
    qmp.fail("the application was not stopped and started again for its work")
time.sleep(2)
if qmp.pixel(qmp.screenshot()[2], 232, 1258) != bytes.fromhex("d95b35"):
    qmp.fail("the work brought the application on screen")
save("work")

# Holding its icon offers to uninstall it, which its page in Settings does.
tap(*HANDLE, "[APPS] home")
time.sleep(1)
position(278, 1258)
button(True)
wait_for("the menu", logged("[LAUNCHER] menu for com.example.tally"))
button(False)
save("launcher-uninstall")
tap(360, 864, "[SETTINGS] page: Tally")
time.sleep(1)
save("settings-tally")
# Its network can be taken away. It is stopped for that, and then told no rather than ended.
tap(616, 764, "[SETTINGS] stopped com.example.tally")
tap(*HANDLE, "[APPS] home")
tap(278, 1258, "[TALLY] network false: permission denied")
tap(360, 620, "[TALLY] count")
save("tally-offline")
tap(*HANDLE, "[APPS] home")
time.sleep(1)
position(278, 1258)
button(True)
wait_for("the menu again", lambda: count("[LAUNCHER] menu for com.example.tally") == 2)
button(False)
tap(360, 864, "[SETTINGS] page: Tally")
tap(360, 332, "[SETTINGS] uninstalled com.example.tally")
print("[PASS] the sample application installs, runs and uninstalls")
command("quit")
