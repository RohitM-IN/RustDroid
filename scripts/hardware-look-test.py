#!/usr/bin/env python3
"""Drives QEMU through QMP and reads the screen: the launcher, themes, settings and the sketch app."""
from hardware import *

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

def apply(x, y, value):
    """Opens the card at x, y, applies what it offers and closes it again."""
    tap(x, y, f"[THEMES] preview = {value}")
    save("themes-preview")
    tap(360, 1280, f"[THEMES] appearance = {value}")
    tap(95, 96, "[THEMES] preview closed")


def tab(x, name):
    tap(x, 228, f"[THEMES] tab = {name}")
    time.sleep(1)


def scroll(to_end):
    """Flings the store to its end, or back to its top."""
    path = [(360, 1150 - 90 * step) for step in range(11)]
    for _ in range(3):
        drag(path if to_end else path[::-1])
        time.sleep(1.5)
    time.sleep(2)


def open_store():
    tap(117, 764, "[THEMES] opened")
    time.sleep(2)


def leave(shot, filled=True):
    """Goes home. The check of the icons is for those that are filled."""
    tap(*HANDLE, "[THEMES] closed")
    if filled:
        wait_for("the home screen", shows(ICONS))
    time.sleep(3)
    save(shot)


# The theme store: a theme changes colours, icons and home screen everywhere, the bar included.
open_store()
wait_for("the store to answer", logged("[THEMES] store offers 9"))
time.sleep(2)
save("themes")
tab(211, "Themes")
apply(532, 890, "light:orbit:horizon")
wait_for("the bar to follow the theme", shows({HANDLE: LIGHT_HANDLE}))
save("themes-light")

# A theme from the store brings the icons it uses; removing it leaves what it painted.
CANDY = "dark:sticker:monogram:paint=ff7ac6.1a0b16.0a0509.5a1f48.2e1f55:font=quicksand"
tap(195, 615, "[THEMES] filter = New")
time.sleep(2)
tap(188, 890, f"[THEMES] preview = {CANDY}")
save("themes-store")
tap(360, 1280, "[THEMES] downloaded bubblegum")
wait_for("its icons", logged("[THEMES] downloaded sticker"))
time.sleep(1)
save("themes-downloaded")
tap(360, 1280, f"[THEMES] appearance = {CANDY}")
tap(620, 96, "[THEMES] removed bubblegum")
tap(95, 96, "[THEMES] preview closed")
leave("home-candy", filled=False)

open_store()
tap(71, 615, "[THEMES] filter = All")
time.sleep(2)
apply(188, 890, "dark:orbit:ribbon")

# A wallpaper brings its colours alone, and Mine goes back to the system's dark ones.
tab(345, "Wallpapers")
apply(532, 890, "light:orbit:ribbon")
tap(522, 1285, "[THEMES] mine: 2 to import")
time.sleep(2)
save("themes-mine")
# A pack that lacks a required icon is refused, saying which; a fit file is imported.
tap(360, 320, "[THEMES] told: Cannot install half: it has no icon for: settings")
time.sleep(1)
save("themes-refused")
click(360, 1264)
time.sleep(2)
tap(360, 475, "[THEMES] imported minty")
time.sleep(2)
tap(198, 548, "[THEMES] appearance = dark:orbit:ribbon")
click(196, 1285)
time.sleep(2)

# A theme app is downloaded and installed, and what it carries is on the shelf.
tab(65, "Featured")
scroll(True)
tap(360, 1115, "[THEMES] installed app org.rustdroid.looks.chalk")
time.sleep(2)
save("themes-app")
scroll(False)

# A typeface changes the words everywhere, and nothing else.
tab(567, "Fonts")
apply(531, 740, "dark:orbit:ribbon:font=lato")
save("themes-fonts")
apply(188, 740, "dark:orbit:ribbon")

# Every other home style, one after another. Each card: whether it is at the end, and where.
tab(654, "Home")
STYLES = {
    "horizon": (False, 532, 890),
    "monogram": (True, 188, 150),
    "split": (True, 532, 150),
    "dial": (True, 188, 730),
}
for style, (at_end, x, y) in STYLES.items():
    scroll(at_end)
    apply(x, y, f"dark:orbit:{style}")
    leave(f"home-{style}")
    open_store()

# Another icon set, on the last of those.
scroll(False)
tab(473, "Icons")
apply(531, 1130, "dark:comet:dial")
save("themes-comet")
leave("home-comet", filled=False)
open_store()
tab(211, "Themes")
apply(188, 890, "dark:orbit:ribbon")
tap(*HANDLE, "[THEMES] closed")
wait_for("the home screen in the first theme", shows(ICONS))


tap(114, 1258, "[SETTINGS] opened")
# The network row's icon.
wait_for("the settings list", shows({(80, 189): bytes.fromhex("2f7dd1")}))
save("settings")

# Search finds a setting on a page below, and going back returns to the results.
tap(632, 96, "[SETTINGS] page: Search")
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

at(720, "[SETTINGS] page: Display")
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
click(192, 1000)
click(408, 1100)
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

click(280, 1264)
wait_for("undo", shows({(360, 640): PAPER, (200, 420): INK}))
tap(440, 1264, "[SKETCH] strokes: 2")
wait_for("redo", shows({(360, 640): RED}))
tap(458, 96, "[SKETCH] gallery: 1")
save("sketch-gallery")
tap(360, 1264, "[SKETCH] strokes: 0")
drag([(120, 500), (600, 500)])
wait_for("a stroke on another drawing", logged("[SKETCH] strokes: 1"))
tap(458, 96, "[SKETCH] gallery: 2")
# The older drawing, on the right.
tap(532, 390, "[SKETCH] strokes: 2")
wait_for("the older drawing back", shows({(360, 640): RED}))
# The eraser rubs out what is under it.
click(560, 1100)
drag([(120, 420), (600, 420)])
wait_for("the line rubbed out", shows({(200, 420): PAPER}))
# Clear is in the menu of the three dots.
click(632, 96)
time.sleep(1)
click(360, 324)
wait_for("clear", shows({(360, 640): PAPER}))
home()
wait_for("the home screen at the end", shows(ICONS))

print(f"[PASS] the launcher, themes, settings and the sketch app on {width}x{height}")
command("quit")
