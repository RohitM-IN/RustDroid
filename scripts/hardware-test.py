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

def theme(x, y, value):
    """Looks at the preview of a choice, and applies it."""
    tap(x, y, f"[THEMES] preview = {value}")
    save("themes-preview")
    tap(532, 1292, f"[THEMES] appearance = {value}")


# Themes: a ready-made one changes colours and icons everywhere, the bar included.
tap(117, 764, "[THEMES] opened")
theme(531, 413, "light:mono:split")
wait_for("the bar follow the theme", shows({HANDLE: LIGHT_HANDLE}))
save("themes")
tap(*HANDLE, "[THEMES] closed")
save("launcher-mono")
tap(117, 764, "[THEMES] opened")
theme(189, 250, "dark:orbit:ribbon")
# Every other home style, then back to the first.
STYLES = {"horizon": (360, 1096), "monogram": (588, 1096), "split": (132, 1268), "dial": (360, 1268)}
for style, at in STYLES.items():
    theme(*at, f"dark:orbit:{style}")
    tap(*HANDLE, "[THEMES] closed")
    wait_for(f"the {style} home screen", shows(ICONS))
    time.sleep(1)
    save(f"home-{style}")
    tap(117, 764, "[THEMES] opened")
theme(531, 890, "dark:comet:dial")
save("themes-comet")
tap(*HANDLE, "[THEMES] closed")
time.sleep(1)
save("home-comet")
tap(117, 764, "[THEMES] opened")
theme(189, 250, "dark:orbit:ribbon")
tap(*HANDLE, "[THEMES] closed")
wait_for("the home screen in the first theme", shows(ICONS))

def at(y, expected):
    """Taps the row of Settings at that height."""
    tap(360, y, expected)


def back(expected):
    tap(64, 56, expected)


tap(114, 1258, "[SETTINGS] opened")
# The network row's icon.
wait_for("the settings list", shows({(80, 325): bytes.fromhex("2f7dd1")}))
save("settings")

# Search finds a setting on a page below, and going back returns to the results.
at(216, "[SETTINGS] page: Search")
for letter, key in (("d", (220, 1124)), ("a", (80, 1124)), ("r", (255, 1028)), ("k", (570, 1124))):
    tap(*key, "[SETTINGS] search: " + "dark"[:"dark".index(letter) + 1])
save("settings-search")
at(460, "[SETTINGS] page: Display")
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

at(856, "[SETTINGS] page: Display")
save("settings-display-dark")
at(280, "[SETTINGS] theme = light")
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
click(442, 1308)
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
tap(324, 92, "[SKETCH] strokes: 2")
wait_for("redo", shows({(360, 640): RED}))
tap(136, 92, "[SKETCH] gallery: 1")
save("sketch-gallery")
tap(576, 92, "[SKETCH] strokes: 0")
drag([(120, 500), (600, 500)])
wait_for("a stroke on another drawing", logged("[SKETCH] strokes: 1"))
tap(136, 92, "[SKETCH] gallery: 2")
# The older drawing, on the right.
tap(528, 400, "[SKETCH] strokes: 2")
wait_for("the older drawing back", shows({(360, 640): RED}))
# The eraser rubs out what is under it.
click(580, 1308)
drag([(120, 420), (600, 420)])
wait_for("the line rubbed out", shows({(200, 420): PAPER}))
click(628, 92)
wait_for("clear", shows({(360, 640): PAPER}))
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


# Each line a card has pushes its button, and what follows, down.
NETWORK, STORAGE, LINE = 388, 912, 116
tap(278, 1258, "[INFO] opened")
ask(NETWORK, DENY, "network-state", "[INFO] network: denied")
# Refused once: asking again puts the question again.
ask(NETWORK + LINE, ONCE, "network-state", "[INFO] network: granted")
tap(*HANDLE, "[APPS] home")
# Longer than "one time" lasts away from the screen.
time.sleep(65)
tap(278, 1258, "[INFO] network: not allowed now")
ask(NETWORK, ALWAYS, "network-state", "[INFO] network: granted")
ask(STORAGE, DENY, "storage-info", "[INFO] storage: denied")
ask(STORAGE + LINE, DENY, "storage-info", "[INFO] storage: denied")
# Refused twice: no more questions.
questions = count("[DIALOG] asking")
tap(360, STORAGE + LINE, "[INFO] storage: blocked")
if count("[DIALOG] asking") != questions:
    fail("asked again after two refusals")
save("info")
tap(*HANDLE, "[APPS] home")

# Settings: allow storage from the application's page, take the network back in Privacy.
tap(114, 1258, "[SETTINGS] opened")
at(488, "[SETTINGS] page: Apps")
save("settings-apps")
at(564, "[SETTINGS] page: Device info")
save("settings-app")
at(764, "[SETTINGS] page: Storage space")
at(216, "[SETTINGS] storage-info = Allow")
save("settings-choice")
back("[SETTINGS] page: Device info")
back("[SETTINGS] page: Apps")
back("[SETTINGS] page: Settings")
at(604, "[SETTINGS] page: Permission manager")
save("settings-privacy")
at(216, "[SETTINGS] page: Network connections")
at(216, "[SETTINGS] page: Network connections")
at(448, "[SETTINGS] network-state = Deny")
tap(*HANDLE, "[SETTINGS] closed")
tap(278, 1258, "[INFO] network: denied")
if count("[INFO] storage: granted") < 1:
    fail("the permission given in settings did not take effect")
tap(*HANDLE, "[APPS] home")

# An installed application sees almost nothing, and is ended by a call it may not make.
click(606, 1258)
wait_for("the sandbox report",
         logged('[APP-PROBE] sandbox shows ["/data", "/app/app"]'))
wait_for("the sandbox to end it", logged("org.example.test exited (Signal(31))"))
if logged("[APP-PROBE] still running")():
    fail("a forbidden call returned")
wait_for("the rest of the system carrying on", shows(ICONS))

# Uninstall it.
tap(114, 1258, "[SETTINGS] opened")
at(488, "[SETTINGS] page: Apps")
at(1028, "[SETTINGS] page: Test")
save("settings-uninstall")
at(332, "[SETTINGS] uninstalled org.example.test")
tap(*HANDLE, "[SETTINGS] closed")
wait_for("its icon to go", lambda: pixel(screenshot()[2], 560, 1258) != ICONS[(560, 1258)])

# The calculator, clock and notes, listed after Themes.
def launch(x, app):
    tap(x, 764, f"[APPS] opened com.rustdroid.{app}")
    time.sleep(1.5)


launch(117, "calculator")
for at_key, sum_now in (((114, 1082), "1"), ((606, 1082), "1+"), ((278, 1082), "1+2"), ((606, 1250), "3")):
    tap(*at_key, f"[CALCULATOR] {sum_now}")
save("calculator")
tap(*HANDLE, "[APPS] home")

launch(279, "clock")
save("clock")
tap(359, 200, "[CLOCK] Stopwatch")
click(510, 768)
time.sleep(2)
save("clock-stopwatch")
tap(577, 200, "[CLOCK] Timer")
click(131, 908)
time.sleep(0.5)
click(510, 768)
wait_for("the timer to finish", logged("[CLOCK] time is up"))
save("clock-timer")
tap(*HANDLE, "[APPS] home")

launch(603, "notes")
tap(590, 96, "[NOTES] new")
for key in ((428, 1120), (533, 1028)):
    tap(*key, "[NOTES] typed")
save("notes-writing")
tap(116, 96, "[NOTES] closed: 1")
save("notes")
tap(*HANDLE, "[APPS] home")
# The note is still there for a new process.
tap(114, 1258, "[SETTINGS] opened")
at(488, "[SETTINGS] page: Apps")
at(796, "[SETTINGS] page: Notes")
at(216, "[APPS] stopped com.rustdroid.notes")
tap(*HANDLE, "[SETTINGS] closed")
tap(603, 764, "[NOTES] loaded: 1")
tap(*HANDLE, "[APPS] home")

def files_back():
    """Swipes in from the side, the only way back within Files."""
    before = count("[FILES] back")
    time.sleep(0.5)
    drag([(4, 700), (300, 700)])
    wait_for("back within Files", lambda: count("[FILES] back") > before)


# A note exported, seen in Files, and deleted there. Back from an app's first screen goes home.
launch(603, "notes")
tap(360, 236, "[NOTES] opened")
tap(479, 96, "[NOTES] exported Note 1.txt")
tap(*HANDLE, "[APPS] home")
launch(441, "files")
tap(360, 748, "[FILES] place: Shared")
tap(192, 400, "[FILES] opened Note 1.txt")
save("files-note")
files_back()
# The SD card has folders; the system's files are there to read.
files_back()
tap(360, 864, "[FILES] place: SD card")
save("files-card")
tap(192, 400, "[FILES] folder Photos")
tap(192, 400, "[FILES] opened hello.txt")
files_back()
files_back()
files_back()
tap(360, 980, "[FILES] place: System")
save("files-system")
tap(192, 400, "[FILES] folder etc")
files_back()
files_back()
before = count("[APPS] home")
time.sleep(1)
drag([(4, 700), (300, 700)])
wait_for("home from an app", lambda: count("[APPS] home") > before)
# A drawing exported is a picture there.
tap(442, 1258, "[APPS] opened com.rustdroid.sketch")
time.sleep(1.5)
# A colour, as the eraser was left on.
click(80, 1206)
drag([(120, 420), (600, 420)])
tap(136, 92, "[SKETCH] gallery")
tap(360, 92, "[SKETCH] exported")
tap(*HANDLE, "[APPS] home")
tap(441, 764, "[APPS] opened com.rustdroid.files")
time.sleep(1.5)
tap(360, 748, "[FILES] place: Shared")
tap(192, 400, "[FILES] opened Drawing")
wait_for("the line in the picture", lambda: pixel(screenshot()[2], 360, 483)[0] < 100)
save("files-drawing")
tap(*HANDLE, "[APPS] home")

# Holding an application opens its menu: into the dock, and to its page in Settings.
def hold(x, y, app):
    before = count(f"[LAUNCHER] menu for com.rustdroid.{app}")
    time.sleep(0.7)
    position(x, y)
    button(True)
    wait_for("the menu", lambda: count(f"[LAUNCHER] menu for com.rustdroid.{app}") > before)
    button(False)


hold(117, 764, "calculator")
save("launcher-menu")
tap(360, 812, "[LAUNCHER] dock changed")
save("launcher-dock")
# A timer rings although its application is not on screen.
def start_timer():
    click(131, 908)
    time.sleep(0.5)
    click(510, 768)
    time.sleep(1)


launch(279, "clock")
rung = count("[CLOCK] time is up")
start_timer()
tap(*HANDLE, "[APPS] home")
wait_for("the alarm to open the clock", logged("[TIME] alarm: opened com.rustdroid.clock"))
wait_for("the timer to ring", lambda: count("[CLOCK] time is up") > rung)
save("clock-rang")

# Force stopping it cancels its alarms.
start_timer()
tap(*HANDLE, "[APPS] home")
woken = count("[TIME] alarm: opened")
hold(279, 764, "clock")
tap(360, 708, "[SETTINGS] page: Clock")
save("settings-app-size")
at(216, "[APPS] stopped com.rustdroid.clock")
wait_for("its alarms to go", logged("[TIME] alarms cancelled: com.rustdroid.clock"))
time.sleep(12)
if count("[TIME] alarm: opened") != woken:
    fail("a force stopped clock was opened by its alarm")
tap(*HANDLE, "[SETTINGS] closed")

# Date and time, found by searching and chosen with the enter key.
tap(114, 1258, "[SETTINGS] opened")
at(216, "[SETTINGS] page: Search")
for so_far, key in (("z", (154, 1216)), ("zo", (603, 1028)), ("zon", (498, 1216)), ("zone", (183, 1028))):
    tap(*key, f"[SETTINGS] search: {so_far} (")
tap(652, 1312, "[SETTINGS] page: Date & time")
save("settings-time")
tap(360, 764, "[SETTINGS] zone = UTC")
save("settings-time-new-york")
tap(*HANDLE, "[SETTINGS] closed")

# Swiping in from a side goes back: a page, then home.
tap(114, 1258, "[SETTINGS] opened")
at(216, "[SETTINGS] page: Search")
before = count("[SETTINGS] page: Settings")
drag([(4, 700), (300, 700)])
wait_for("the page before", lambda: count("[SETTINGS] page: Settings") > before)
drag([(715, 700), (400, 700)])
wait_for("home", logged("[SETTINGS] closed"))

# Notifications, the lock screen, the keyboard, the clipboard and saved state.
def panel():
    time.sleep(1)
    before = count("[BAR] panel opened")
    drag([(360, 20), (360, 700)])
    wait_for("the panel", lambda: count("[BAR] panel opened") > before)
    time.sleep(1)


def card(y):
    """Whether something lies on the plain background at that height: a notification's card."""
    pixels = screenshot()[2]
    # Just inside the card against just outside it, as the wallpaper changes further off.
    inside, outside = pixel(pixels, 40, y), pixel(pixels, 32, y)
    return sum(abs(a - b) for a, b in zip(inside, outside)) > 6


def ring_timer():
    """Sets the clock's timer for ten seconds, leaves, and waits for it to ring."""
    launch(279, "clock")
    tap(577, 200, "[CLOCK] Timer")
    # Reset, ten seconds more, start.
    for at_key in ((210, 768), (131, 908), (510, 768)):
        time.sleep(0.7)
        click(*at_key)
    rung = count("[CLOCK] time is up")
    time.sleep(1)
    tap(*HANDLE, "[APPS] home")
    wait_for("the timer to ring", lambda: count("[CLOCK] time is up") > rung)
    time.sleep(3)
    tap(*HANDLE, "[APPS] home")


def unlock_again():
    before = count("[LOCK] unlocked")
    time.sleep(1)
    drag([(360, 1200), (360, 300)])
    wait_for("the screen to unlock", lambda: count("[LOCK] unlocked") > before)
    time.sleep(1.5)


# The panel's first card, and its cross, which takes it away.
CARD_ROW, CROSS = 1108, (636, 1108)
panel()
if card(CARD_ROW):
    click(*CROSS)
    wait_for("the old notification to go", lambda: not card(CARD_ROW))
tap(*HANDLE, "[APPS] home")

posted = count("[NOTIFY] posted")
ring_timer()
wait_for("a notification", lambda: count("[NOTIFY] posted") > posted)
panel()
if not card(CARD_ROW):
    fail("the notification is not in the panel")
save("panel-notification")
tap(603, 930, "[LOCK] locked")
time.sleep(2)
if not card(624):
    fail("the notification is not on the lock screen")
save("lock-notification")
unlock_again()
panel()
tap(300, CARD_ROW, "[APPS] opened com.rustdroid.clock")
time.sleep(1.5)
tap(*HANDLE, "[APPS] home")
panel()
if card(CARD_ROW):
    fail("a tapped notification stayed")
tap(*HANDLE, "[APPS] home")

# Three letters, then copied and pasted with the keys on the symbols page.
launch(603, "notes")
# A note opened earlier is still open. On the list, this is only the title.
click(116, 96)
time.sleep(1)
tap(590, 96, "[NOTES] new")
time.sleep(1)
for at_key in ((431, 1124), (184, 1028), (640, 1124)):
    tap(*at_key, "[NOTES] typed")
click(68, 1316)
time.sleep(1)
click(175, 1316)
time.sleep(1)
# Pasting nothing types nothing, so this also shows that copy worked.
tap(546, 1316, "[NOTES] typed")
save("notes-pasted")
tap(*HANDLE, "[APPS] home")

# Longer than an application is kept in the background.
time.sleep(320)
loaded = count("[NOTES] loaded")
launch(603, "notes")
if count("[NOTES] loaded") == loaded:
    fail("notes was not stopped in the background")
# Only an open note takes what is typed. The keyboard starts on letters again.
tap(431, 1124, "[NOTES] typed")
save("notes-restored")
tap(*HANDLE, "[APPS] home")

# Notifications turned off for the clock, on its page in Settings.
hold(279, 764, "clock")
tap(360, 708, "[SETTINGS] page: Clock")
time.sleep(1)
click(360, 448)
time.sleep(1.5)
save("notifications-off")
tap(*HANDLE, "[SETTINGS] closed")
posted = count("[NOTIFY] posted")
ring_timer()
panel()
if count("[NOTIFY] posted") != posted or card(CARD_ROW):
    fail("a notification although they are turned off")
tap(*HANDLE, "[APPS] home")

print(f"[PASS] launcher, settings, permissions, notifications and sandbox on {width}x{height}")
command("quit")
