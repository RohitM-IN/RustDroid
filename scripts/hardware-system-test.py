#!/usr/bin/env python3
"""Drives QEMU through QMP and reads the screen: the home screen's menu, alarms, the time zone,
going back and the network's switches."""
from hardware import *

uninstall_test_app()

# Holding an application opens its menu: into the dock, and to its page in Settings.

hold(117, 764, "calculator")
save("launcher-menu")
tap(360, 812, "[LAUNCHER] dock changed")
save("launcher-dock")
# A timer rings although its application is not on screen.
def start_timer():
    # The first of the ready-made timers, ten seconds.
    click(360, 732)
    time.sleep(1)


launch(279, "clock")
# A clock just opened is not on its timer.
tap(606, 1284, "[CLOCK] Timer")
rung = count("[CLOCK] time is up")
start_timer()
tap(*HANDLE, "[APPS] home")
wait_for("the alarm to open the clock", logged("[TIME] alarm: opened com.rustdroid.clock"))
wait_for("the timer to ring", lambda: count("[CLOCK] time is up") > rung)
save("clock-rang")
tap(360, 1264, "[CLOCK] stopped")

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
tap(632, 96, "[SETTINGS] page: Search")
for so_far, key in (("z", (154, 1216)), ("zo", (603, 1028)), ("zon", (498, 1216)), ("zone", (183, 1028))):
    tap(*key, f"[SETTINGS] search: {so_far} (")
tap(652, 1312, "[SETTINGS] page: Date & time")
save("settings-time")
tap(360, 764, "[SETTINGS] zone = UTC")
save("settings-time-new-york")
tap(*HANDLE, "[SETTINGS] closed")

# Swiping in from a side goes back: a page, then home.
tap(114, 1258, "[SETTINGS] opened")
tap(632, 96, "[SETTINGS] page: Search")
before = count("[SETTINGS] page: Settings")
drag([(4, 700), (300, 700)])
wait_for("the page before", lambda: count("[SETTINGS] page: Settings") > before)
drag([(715, 700), (400, 700)])
wait_for("home", logged("[SETTINGS] closed"))

# The network's buttons in quick settings. The wired network stands in for mobile data.
DATA, AIRPLANE = (108, 364), (264, 364)


def addresses():
    return count("[NETD] eth0: 10.0.2.15/24")


time.sleep(1)
drag([(360, 20), (360, 700)])
wait_for("the panel", logged("[BAR] panel opened"))
tap(*DATA, "[NETD] wired network off")
time.sleep(5)
save("panel-data-off")
before = addresses()
tap(*DATA, "[NETD] wired network on")
wait_for("its address again", lambda: addresses() > before)
tap(*AIRPLANE, "[NETD] airplane mode on")
time.sleep(5)
save("panel-airplane")
before = addresses()
tap(*AIRPLANE, "[NETD] airplane mode off")
wait_for("its address after airplane mode", lambda: addresses() > before)
tap(*HANDLE, "[APPS] home")

# The same switch in Settings, under the wired network.
tap(114, 1258, "[SETTINGS] opened")
at(216, "[SETTINGS] page: Network & internet")
time.sleep(2)
save("settings-network-airplane")
at(352, "[NETD] airplane mode on")
time.sleep(3)
save("settings-airplane-on")
at(352, "[NETD] airplane mode off")
tap(*HANDLE, "[SETTINGS] closed")

print(f"[PASS] the menu, alarms, the time zone and going back, the network switches, on {width}x{height}")
command("quit")
