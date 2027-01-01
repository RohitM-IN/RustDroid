#!/usr/bin/env python3
"""Drives QEMU through QMP and reads the screen: the applications and files."""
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
tap(442, 1284, "[CLOCK] Stopwatch")
click(360, 1096)
time.sleep(2)
# A lap, while it runs.
click(264, 1096)
time.sleep(1)
save("clock-stopwatch")
tap(606, 1284, "[CLOCK] Timer")
save("clock-timer-wheels")
# The first of the ready-made timers, ten seconds.
tap(360, 732, "[CLOCK] timer 00:10")
wait_for("the timer to finish", logged("[CLOCK] time is up"))
time.sleep(1)
save("clock-timer")
tap(360, 1264, "[CLOCK] stopped")
tap(114, 1284, "[CLOCK] Alarm")
click(360, 1096)
time.sleep(1)
save("clock-alarm-new")
# The choices of a row drop from it, and a tap elsewhere puts them away.
click(360, 876)
time.sleep(1)
save("clock-alarm-repeat")
click(100, 300)
time.sleep(1)
# The tick at the top right saves it.
tap(656, 96, "[CLOCK] alarm set")
save("clock-alarms")
# Off again, so that it does not ring over what follows.
tap(616, 376, "[CLOCK] alarm off")
tap(656, 96, "[CLOCK] menu")
save("clock-menu")
tap(560, 220, "[CLOCK] settings")
save("clock-settings")
# The row of the ring duration drops its choices.
click(360, 438)
time.sleep(1)
save("clock-settings-list")
# Five minutes, then back, and in again to choose alarms to delete.
click(434, 642)
time.sleep(1)
save("clock-settings-chosen")
tap(96, 96, "[CLOCK] back")
tap(656, 96, "[CLOCK] menu")
tap(560, 116, "[CLOCK] edit")
save("clock-edit")
click(360, 216)
time.sleep(1)
save("clock-edit-chosen")
tap(360, 324, "[CLOCK] deleted 1")
save("clock-alarms-deleted")
tap(278, 1284, "[CLOCK] World Clock")
save("clock-world")
click(360, 1096)
time.sleep(1)
save("clock-cities")
# The first of them, Abidjan, and back to the other applications.
click(360, 344)
time.sleep(1)
save("clock-world-city")
tap(*HANDLE, "[APPS] home")

launch(603, "notes")
tap(620, 1296, "[NOTES] new")
for key in ((428, 1120), (533, 1028)):
    tap(*key, "[NOTES] typed")
save("notes-writing")
tap(116, 96, "[NOTES] closed: 1")
save("notes")
tap(*HANDLE, "[APPS] home")
# The note is still there for a new process.
tap(114, 1258, "[SETTINGS] opened")
at(352, "[SETTINGS] page: Apps")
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


# A note saved with the picker, opened again with it, seen in Files and deleted there. Back from an app's first screen goes home.
launch(603, "notes")
tap(360, 236, "[NOTES] opened")
tap(479, 96, "[PICKER] asked by com.rustdroid.notes")
save("picker-places")
tap(360, 280, "[PICKER] in Shared")
tap(360, 1300, "[NOTES] saved Note 1.txt")
tap(64, 96, "[NOTES] closed: 1")
# "Open" gives a copy of the one file chosen. Back from the picker's first screen gives it up,
# and so does going home.
tap(632, 96, "[PICKER] asked by com.rustdroid.notes")
time.sleep(1)
drag([(4, 700), (300, 700)])
wait_for("the picker to go", logged("[PICKER] cancelled"))
tap(632, 96, "[PICKER] asked by com.rustdroid.notes")
tap(*HANDLE, "[PICKER] cancelled")
launch(603, "notes")
tap(632, 96, "[PICKER] asked by com.rustdroid.notes")
tap(360, 280, "[PICKER] in Shared")
save("picker-open")
tap(360, 280, "[NOTES] imported")
if count("[PICKER] opened Note 1.txt") != 1:
    fail("the file was not the one chosen")
tap(631, 96, "[NOTES] deleted: 1")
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
click(80, 1000)
drag([(120, 420), (600, 420)])
# Export is in the menu of the three dots.
click(632, 96)
time.sleep(1)
tap(360, 220, "[SKETCH] exported")
tap(*HANDLE, "[APPS] home")
tap(441, 764, "[APPS] opened com.rustdroid.files")
time.sleep(1.5)
tap(360, 748, "[FILES] place: Shared")
tap(192, 400, "[FILES] opened Drawing")
wait_for("the line in the picture", lambda: pixel(screenshot()[2], 360, 555)[0] < 100)
save("files-drawing")
tap(*HANDLE, "[APPS] home")

print(f"[PASS] the applications and files on {width}x{height}")
command("quit")
