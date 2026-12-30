"""What the parts of the hardware test share. Importing it connects to the machine and waits for
the home screen."""
import sys
import time

import qmp
from qmp import (HANDLE, button, position, click, command, count, drag, fail, home, inked,
                 logged, save, screenshot, shows, tap, wait_for)

qmp.connect(sys.argv[1], sys.argv[2])
log, width, height = qmp.log, qmp.width, qmp.height
pixel = qmp.pixel

# Flat spots on the two application icons, clear of their drawings.
ICONS = {(68, 1258): bytes.fromhex("6d5bd0"), (232, 1258): bytes.fromhex("c2417a"),
         (396, 1258): bytes.fromhex("2f9e6b"), (560, 1258): bytes.fromhex("2f7dd1")}
# A corner of the wallpaper away from both glows.
CORNER = (700, 1350)
# The colour of the system bar's handle in the light theme.
LIGHT_HANDLE = bytes.fromhex("1c1826")


PAPER, INK, RED = (bytes.fromhex(c) for c in ("fbf8f4", "1c1826", "e5484d"))

def brightness(low, high):
    """Waits until the corner is that bright: dark and light themes differ widely."""
    return lambda: low <= sum(pixel(screenshot()[2], *CORNER)) <= high


if (width, height) != (720, 1440):
    fail(f"unexpected screen size {width}x{height}")
wait_for("the home screen", shows(ICONS))
wait_for("the dark theme", brightness(0, 150))

def at(y, expected):
    """Taps the row of Settings at that height."""
    tap(360, y, expected)


def back(expected):
    tap(64, 56, expected)


def launch(x, app):
    tap(x, 764, f"[APPS] opened com.rustdroid.{app}")
    time.sleep(1.5)


def hold(x, y, app):
    before = count(f"[LAUNCHER] menu for com.rustdroid.{app}")
    time.sleep(0.7)
    position(x, y)
    button(True)
    wait_for("the menu", lambda: count(f"[LAUNCHER] menu for com.rustdroid.{app}") > before)
    button(False)


def uninstall_test_app():
    """Removes the application the probe installs, which otherwise takes a place on the home
    screen."""
    wait_for("the test app", logged("[PROBE] installed the test app"))
    tap(114, 1258, "[SETTINGS] opened")
    at(488, "[SETTINGS] page: Apps")
    at(1028, "[SETTINGS] page: Test")
    save("settings-uninstall")
    at(332, "[SETTINGS] uninstalled org.example.test")
    tap(*HANDLE, "[SETTINGS] closed")
    wait_for("its icon to go", lambda: pixel(screenshot()[2], 560, 1258) != ICONS[(560, 1258)])
