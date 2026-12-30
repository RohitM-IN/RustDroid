#!/usr/bin/env python3
"""Drives QEMU through QMP and reads the screen: the applications, files, alarms and the time zone."""
from hardware import *

uninstall_test_app()

# The calculator, clock and notes, listed after Themes.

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

print(f"[PASS] the applications, files, alarms and the time zone on {width}x{height}")
command("quit")
