#!/usr/bin/env python3
"""Opens the gallery, built outside the workspace and installed, and shows every part it has:
each place in the drawer, each whole page and each dialog, then some again in the light theme."""

import sys
import time

import qmp
from qmp import HANDLE, command, drag, logged, save, tap, wait_for

BACK = (96, 96)
# Outside any dialog.
AWAY = (360, 100)
MENU = (56, 98)
PLACES = ["Controls", "Lists", "Writing", "Parts", "Pictures", "Screens", "Long"]
PAGES = ["Places", "Floating", "Form", "Tools", "Panes", "Empty", "Keys", "French", "Viewer",
         "Ready"]


def shown(at, place):
    tap(*at, f"[GALLERY] {place}")


def click(x, y):
    """A tap that nothing is said about."""
    time.sleep(0.7)
    qmp.click(x, y)
    time.sleep(0.7)


def go(place):
    """Through the drawer to a place."""
    click(*MENU)
    shown((300, 168 + 112 * PLACES.index(place)), place)


def hold(x, y):
    """A finger left resting, which chooses a row."""
    time.sleep(0.5)
    qmp.position(x, y)
    qmp.button(True)
    time.sleep(1)
    qmp.button(False)


def page(name):
    """Opens one of the whole pages, from the top of their list."""
    # The last row is only partly on screen.
    shown((300, min(280 + 116 * PAGES.index(name), 1314)), name)


def pixel(x, y):
    return qmp.pixel(qmp.screenshot()[2], x, y)


qmp.connect(sys.argv[1], sys.argv[2])
if not logged("[PACKAGES] installed com.example.gallery 1")():
    qmp.fail("the gallery was not installed")
# Second on the home screen, after Settings. Sketch has the same icon, but is not there until
# the gallery has pushed Info along.
wait_for("the application's icon", lambda: pixel(232, 1258) == bytes.fromhex("2f9e6b"))
tap(278, 1258, "[GALLERY] opened")
time.sleep(1)
save("gallery-controls")

for name in PLACES[1:]:
    go(name)
    save(f"gallery-{name.lower()}")

go("Screens")
for name in PAGES:
    page(name)
    # The keyboard or a picture may still be arriving.
    time.sleep(1)
    save(f"gallery-page-{name.lower()}")
    shown(BACK, "Screens")

# The dialogs are lower on the same page: to its end, then back to where all three show.
for _ in range(2):
    drag([(360, 1200), (360, 100)])
    time.sleep(0.5)
drag([(360, 500), (360, 800)])
for name, y in [("Name", 308), ("Job", 420), ("Menu", 532)]:
    shown((360, y), f"Screens, asking {name}")
    time.sleep(1)
    save(f"gallery-dialog-{name.lower()}")
    shown(AWAY, "Screens")

go("Controls")
shown((360, 1036), "Controls, asking Reset")
save("gallery-dialog-reset")
shown(AWAY, "Controls")

go("Screens")
page("Form")
shown((360, 425), "Form, asking Size")
save("gallery-dialog-size")
shown(AWAY, "Form")
shown(BACK, "Screens")

page("Floating")
shown((630, 96), "Floating, asking More")
save("gallery-dialog-more")
# The popup is at the top right: tap well clear of it.
shown((360, 1200), "Floating")

# The same page in the light theme.
tap(*HANDLE, "[APPS] home")
tap(114, 1258, "[SETTINGS] opened")
tap(360, 720, "[SETTINGS] page: Display")
tap(616, 280, "[SETTINGS] theme = light")
tap(*HANDLE, "[APPS] home")
tap(278, 1258, "[APPS] ")
# The bar of places is white, and the main round button is the accent right through.
wait_for("the light floating bar", lambda: pixel(460, 1283) == b"\xff\xff\xff")
save("gallery-light-floating")
if pixel(400, 1096) != pixel(400, 1060):
    qmp.fail("the round button is washed out in the light theme")
shown((630, 96), "Floating, asking More")
save("gallery-light-more")
shown((360, 1200), "Floating")
shown(BACK, "Screens")
go("Controls")
save("gallery-light-controls")
tap(*HANDLE, "[APPS] home")
# A drawing opened from Files with the gallery, which cannot read the shared folder: it is
# given a copy.
tap(606, 1258, "[APPS] opened com.rustdroid.sketch")
time.sleep(1.5)
drag([(120, 420), (600, 420)])
click(632, 96)
tap(360, 220, "[SKETCH] exported")
tap(*HANDLE, "[APPS] home")
tap(602, 764, "[APPS] opened com.rustdroid.files")
time.sleep(1.5)
tap(360, 748, "[FILES] place: Shared")
time.sleep(1)
hold(192, 400)
time.sleep(1)
# "More", "Open with…" third in it, and the gallery beside "Cancel": nothing else takes a
# picture.
click(630, 1300)
time.sleep(1)
click(360, 1040)
time.sleep(1)
save("open-with")
# "Always", then the gallery.
click(360, 1152)
time.sleep(1)
save("open-with-always")
tap(360, 1040, "[GALLERY] got Drawing")
time.sleep(1)
save("open-with-gallery")
if not logged("[APPS] bmp files from com.rustdroid.files open with com.example.gallery")():
    qmp.fail("the choice was not kept")
# Asked again of Files, which has the file still chosen: no sheet this time.
click(360, 1264)
tap(*HANDLE, "[APPS] home")
tap(602, 764, "[APPS] opened com.rustdroid.files")
time.sleep(1.5)
click(630, 1300)
time.sleep(1)
tap(360, 1040, "[GALLERY] got Drawing")
# The choice is listed after the applications in Settings, and a tap forgets it.
click(360, 1264)
tap(*HANDLE, "[APPS] home")
tap(114, 1258, "[SETTINGS] opened")
tap(360, 352, "[SETTINGS] page: Apps")
for _ in range(4):
    drag([(360, 1200), (360, 200)])
    time.sleep(0.6)
save("default-apps")
tap(360, 1284, "[SETTINGS] default apps: 0")
# A package on the SD card, shown for what it asks before it is installed.
time.sleep(1)
tap(360, 1164, "[SETTINGS] page: Install a package")
time.sleep(1)
save("install-list")
tap(360, 216, "[SETTINGS] page: Tally")
time.sleep(1)
save("install-page")
tap(360, 216, "[SETTINGS] installed com.example.tally")
time.sleep(1)
if not logged("[PACKAGES] installed com.example.tally 1")():
    qmp.fail("the package was not installed")
save("installed")
command("quit")
sys.exit(0)
print("[PASS] the gallery shows every place, page and dialog, in dark and in light")
command("quit")
