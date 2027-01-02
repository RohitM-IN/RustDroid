#!/usr/bin/env python3
"""Drives QEMU through QMP and reads the screen: notifications, the lock screen, the keyboard and saved state."""
from hardware import *

uninstall_test_app()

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
    tap(606, 1284, "[CLOCK] Timer")
    # The first of the ready-made timers, ten seconds.
    time.sleep(0.7)
    click(360, 732)
    rung = count("[CLOCK] time is up")
    time.sleep(1)
    tap(*HANDLE, "[APPS] home")
    wait_for("the timer to ring", lambda: count("[CLOCK] time is up") > rung)
    time.sleep(3)
    tap(360, 1264, "[CLOCK] stopped")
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
# "Do Not Disturb" and "Mute" are switched on and off again.
for x, y, name in ((180, 630, "do not disturb"), (276, 504, "muted")):
    click(x, y)
    wait_for(f"{name} on", logged(f"[BAR] {name} = true"))
    save(f"panel-{name.split()[-1]}")
    time.sleep(2.5)
    click(x, y)
    wait_for(f"{name} off", logged(f"[BAR] {name} = false"))
    time.sleep(2.5)
# "Do Not Disturb" and "Mute" are switched on and off again.
for x, y, name in ((180, 630, "do not disturb"), (276, 504, "muted")):
    click(x, y)
    wait_for(f"{name} on", logged(f"[BAR] {name} = true"))
    save(f"panel-{name.split()[-1]}")
    time.sleep(2.5)
    click(x, y)
    wait_for(f"{name} off", logged(f"[BAR] {name} = false"))
    time.sleep(2.5)
# The brightness slider dims the screen, and brings it back.
def light():
    """How light the round button of Settings, at the top of the panel, is."""
    return sum(pixel(screenshot()[2], 500, 60))
full = light()
drag([(610, 470), (610, 660)])
wait_for("the brightness to be kept", logged("[BAR] brightness = "))
wait_for("a dimmer screen", lambda: light() < full * 3 // 4)
save("panel-dimmed")
drag([(610, 600), (610, 440)])
wait_for("full brightness", logged("[BAR] brightness = 100"))
wait_for("the screen as it was", lambda: light() >= full - 6)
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

# The timer's button, which starts it again from the panel.
ring_timer()
panel()
save("notification-button")
rung = count("[CLOCK] time is up")
restarted = count("[CLOCK] timer restarted")
click(360, CARD_ROW + 96)
wait_for("the timer again", lambda: count("[CLOCK] timer restarted") > restarted)
wait_for("it to ring again", lambda: count("[CLOCK] time is up") > rung)
time.sleep(3)
tap(360, 1264, "[CLOCK] stopped")
tap(*HANDLE, "[APPS] home")
# It popped up or did not, as the Clock was or was not on screen by then.
panel()
click(*CROSS)
wait_for("the notification to go", lambda: not card(CARD_ROW))
tap(*HANDLE, "[APPS] home")

# Three letters, then copied and pasted with the keys on the symbols page.
launch(603, "notes")
# A note opened earlier is still open. On the list, this is only the title.
click(116, 96)
time.sleep(1)
tap(620, 1296, "[NOTES] new")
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

# Longer than the test lets Notes stay in the background: 15 seconds.
time.sleep(18)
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

# A timer that is up shows over the lock screen, which is there again once it is stopped.
launch(279, "clock")
tap(606, 1284, "[CLOCK] Timer")
rung = count("[CLOCK] time is up")
time.sleep(0.7)
click(360, 732)
time.sleep(1)
tap(*HANDLE, "[APPS] home")
panel()
tap(603, 930, "[LOCK] locked")
wait_for("the timer to ring", lambda: count("[CLOCK] time is up") > rung)
time.sleep(3)
save("lock-ringing")
unlocked = count("[LOCK] unlocked")
drag([(360, 1200), (360, 300)])
time.sleep(2)
if count("[LOCK] unlocked") != unlocked:
    fail("unlocked from under a ringing timer")
tap(360, 1264, "[CLOCK] stopped")
time.sleep(1)
unlock_again()

print(f"[PASS] notifications, the lock screen, the keyboard and saved state on {width}x{height}")
command("quit")
