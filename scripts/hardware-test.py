#!/usr/bin/env python3
"""Drives QEMU through QMP: uses the launcher, settings and the sketch app, and reads the screen."""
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
if inked(200, 250, 320, 130, pixel(screenshot()[2], 200, 250)) < 2000:
    fail("there is no clock")
save("launcher")

# The drawer: pulled up, searched and put away again.
drag([(360, 900), (360, 300)])
wait_for("the drawer", logged("[LAUNCHER] drawer opened"))
save("drawer")
tap(360, 180, "[LAUNCHER] typing")
tap(150, 1124, "[LAUNCHER] search: s")
save("drawer-search")
# Shift makes one capital, ?123 shows the symbols, a held key shows above the finger, and
# delete goes on while it is held.
click(56, 1220)
tap(80, 1124, "[LAUNCHER] search: sA")
save("drawer-capitals")
click(68, 1316)
position(40, 1028)
button(True)
wait_for("a symbol", logged("[LAUNCHER] search: sA1"))
save("drawer-symbols")
button(False)
typed = count("[LAUNCHER] search: ")
position(664, 1220)
button(True)
wait_for("delete to repeat", lambda: count("[LAUNCHER] search: ") >= typed + 4)
button(False)
drag([(360, 110), (360, 900)])
wait_for("the home screen again", shows(ICONS))

# Themes: a ready-made one changes colours and icons everywhere, the bar included.
tap(117, 764, "[THEMES] opened")
tap(531, 413, "[THEMES] appearance = light:mono:split")
wait_for("the bar follow the theme", shows({HANDLE: LIGHT_HANDLE}))
save("themes")
tap(*HANDLE, "[THEMES] closed")
save("launcher-mono")
tap(117, 764, "[THEMES] opened")
tap(189, 250, "[THEMES] appearance = dark:orbit:ribbon")
# Every other home style, then back to the first.
STYLES = {"horizon": (360, 1096), "monogram": (588, 1096), "split": (132, 1268), "dial": (360, 1268)}
for style, at in STYLES.items():
    tap(*at, f"[THEMES] appearance = dark:orbit:{style}")
    tap(*HANDLE, "[THEMES] closed")
    wait_for(f"the {style} home screen", shows(ICONS))
    time.sleep(1)
    save(f"home-{style}")
    tap(117, 764, "[THEMES] opened")
tap(531, 890, "[THEMES] appearance = dark:comet:dial")
save("themes-comet")
tap(*HANDLE, "[THEMES] closed")
time.sleep(1)
save("home-comet")
tap(117, 764, "[THEMES] opened")
tap(189, 250, "[THEMES] appearance = dark:orbit:ribbon")
tap(*HANDLE, "[THEMES] closed")
wait_for("the home screen in the first theme", shows(ICONS))

def at(y, expected):
    """Taps the row of Settings at that height."""
    tap(360, y, expected)


def back(expected):
    tap(64, 56, expected)


tap(114, 1258, "[SETTINGS] opened")
# The network row's icon.
wait_for("the settings list", shows({(56, 416): bytes.fromhex("2f7dd1")}))
save("settings")

# Search finds a setting on a page below, and going back returns to the results.
at(288, "[SETTINGS] page: Search")
for letter, key in (("d", (220, 1124)), ("a", (80, 1124)), ("r", (255, 1028)), ("k", (570, 1124))):
    tap(*key, "[SETTINGS] search: " + "dark"[:"dark".index(letter) + 1])
save("settings-search")
at(168, "[SETTINGS] page: Display")
back("[SETTINGS] page: Search")

# A longer list of results, flicked: it goes on moving after the finger has gone.
for results in range(3):
    tap(630, 1216, "[SETTINGS] search: ")
tap(630, 1216, "[SETTINGS] search:  (")
tap(80, 1124, "[SETTINGS] search: a (")
time.sleep(0.7)
rests = count("[SETTINGS] at rest")
position(360, 800)
button(True)
for y in (700, 600, 500):
    time.sleep(0.02)
    position(360, y)
button(False)
wait_for("the list to come to rest", lambda: count("[SETTINGS] at rest") > rests)
save("settings-scrolled")

back("[SETTINGS] page: Settings")

at(920, "[SETTINGS] page: Display")
save("settings-display-dark")
at(352, "[SETTINGS] theme = light")
wait_for("the light theme", brightness(600, 765))
wait_for("the bar to follow the theme", shows({HANDLE: LIGHT_HANDLE}))
save("settings-display")
back("[SETTINGS] page: Settings")
save("settings-light")
tap(*HANDLE, "[SETTINGS] closed")
wait_for("the home screen in the new theme", shows(ICONS))
wait_for("a light home screen", brightness(600, 765))
save("launcher-light")

# The installed application: open, leave with Home, and come back.
click(442, 1258)
wait_for("the sketch app to open", logged("[SKETCH] opened"))
wait_for("an empty page", shows({(360, 500): PAPER}))
wait_for("the bar above the application", shows({HANDLE: LIGHT_HANDLE}))

drag([(120, 420), (600, 420)])
wait_for("a stroke", logged("[SKETCH] strokes: 1"))
wait_for("the ink along the drag", shows({(200, 420): INK, (520, 420): INK, (360, 500): PAPER}))

# The second colour and the widest brush.
click(192, 1206)
click(580, 1308)
drag([(160, 800), (360, 640), (560, 800)])
wait_for("a second stroke", logged("[SKETCH] strokes: 2"))
wait_for("red ink", shows({(360, 640): RED, (200, 420): INK}))
save("sketch")

home()
wait_for("sketch to leave the screen", logged("[SKETCH] visible: false"))
wait_for("the home screen again", shows(ICONS))
click(442, 1258)
wait_for("sketch to return", logged("[SKETCH] visible: true"))
wait_for("the drawing still there", shows({(360, 640): RED, (200, 420): INK}))
if log.read_text(errors="replace").count("Started com.rustdroid.sketch") != 1:
    fail("reopening started a second process")

click(476, 92)
wait_for("undo", shows({(360, 640): PAPER, (200, 420): INK}))
click(628, 92)
wait_for("clear", shows({(200, 420): PAPER}))
home()
wait_for("the home screen at the end", shows(ICONS))

# Permissions, as on Android: refuse, allow one time, allow always, refuse for good.
ALWAYS, ONCE, DENY = 938, 1042, 1146


def answer(y, what):
    wait_for("the question", logged(f"[DIALOG] asking com.rustdroid.info {what}"))
    time.sleep(1)
    save(f"dialog-{what}")
    click(360, y)


def ask(button_y, choice, what, expected):
    before = count(f"[DIALOG] asking com.rustdroid.info {what}")
    after = count(expected)
    time.sleep(0.7)
    click(360, button_y)
    wait_for("the question", lambda: count(f"[DIALOG] asking com.rustdroid.info {what}") > before)
    time.sleep(1)
    save(f"dialog-{what}")
    click(360, choice)
    wait_for(expected, lambda: count(expected) > after)


NETWORK, STORAGE = 464, 864
tap(278, 1258, "[INFO] opened")
ask(NETWORK, DENY, "network-state", "[INFO] network: denied")
# Refused once: asking again puts the question again.
ask(NETWORK, ONCE, "network-state", "[INFO] network: granted")
tap(*HANDLE, "[APPS] home")
# Longer than "one time" lasts away from the screen.
time.sleep(65)
tap(278, 1258, "[INFO] network: not allowed now")
ask(NETWORK, ALWAYS, "network-state", "[INFO] network: granted")
ask(STORAGE, DENY, "storage-info", "[INFO] storage: denied")
ask(STORAGE, DENY, "storage-info", "[INFO] storage: denied")
# Refused twice: no more questions.
questions = count("[DIALOG] asking")
tap(360, STORAGE, "[INFO] storage: blocked")
if count("[DIALOG] asking") != questions:
    fail("asked again after two refusals")
save("info")
tap(*HANDLE, "[APPS] home")

# Settings: allow storage from the application's page, take the network back in Privacy.
tap(114, 1258, "[SETTINGS] opened")
at(552, "[SETTINGS] page: Apps")
save("settings-apps")
at(296, "[SETTINGS] page: Device info")
save("settings-app")
at(720, "[SETTINGS] page: Storage space")
at(296, "[SETTINGS] storage-info = Allow")
save("settings-choice")
back("[SETTINGS] page: Device info")
back("[SETTINGS] page: Apps")
back("[SETTINGS] page: Settings")
at(668, "[SETTINGS] page: Permission manager")
save("settings-privacy")
at(296, "[SETTINGS] page: Network connections")
at(296, "[SETTINGS] page: Network connections")
at(528, "[SETTINGS] network-state = Deny")
tap(*HANDLE, "[SETTINGS] closed")
tap(278, 1258, "[INFO] network: denied")
if count("[INFO] storage: granted") < 1:
    fail("the permission given in settings did not take effect")
tap(*HANDLE, "[APPS] home")

# An installed application sees almost nothing, and is ended by a call it may not make.
click(606, 1258)
wait_for("the sandbox report",
         logged('[APP-PROBE] sandbox shows ["/app/app"]'))
wait_for("the sandbox to end it", logged("org.example.test exited (Signal(31))"))
if logged("[APP-PROBE] still running")():
    fail("a forbidden call returned")
wait_for("the rest of the system carrying on", shows(ICONS))

# Uninstall it.
tap(114, 1258, "[SETTINGS] opened")
at(552, "[SETTINGS] page: Apps")
at(528, "[SETTINGS] page: Test")
save("settings-uninstall")
at(412, "[SETTINGS] uninstalled org.example.test")
tap(*HANDLE, "[SETTINGS] closed")
wait_for("its icon to go", lambda: pixel(screenshot()[2], 560, 1258) != ICONS[(560, 1258)])

print(f"[PASS] launcher, settings, permissions and sandbox on {width}x{height}")
command("quit")
