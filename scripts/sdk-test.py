#!/usr/bin/env python3
"""Opens the sample application, built outside the workspace and installed, and uses it."""
import sys

import qmp
from qmp import HANDLE, command, count, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])
if not logged("[PACKAGES] installed com.example.tally 1")():
    qmp.fail("the sample application was not installed")

# Second on the home screen, after Settings.
tap(279, 780, "[TALLY] opened")
tap(360, 620, "[TALLY] count 1")
tap(360, 620, "[TALLY] count 2")
tap(360, 1144, "[DIALOG] asking com.example.tally storage-info")
# The dialog ignores taps for a moment after it appears; "Allow always".
tap(360, 938, "[TALLY] room")
save("tally")
tap(*HANDLE, "[APPS] home")
# What it counted is still there when it comes back.
tap(279, 780, "[APPS] ")
tap(360, 620, "[TALLY] count 3")
if count("[TALLY] opened") != 1:
    qmp.fail("the application did not stay running")

print("[PASS] the sample application installs and runs")
command("quit")
