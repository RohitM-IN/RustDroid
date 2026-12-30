#!/usr/bin/env python3
"""Drives QEMU through QMP and reads the screen: permissions, the sandbox and uninstalling."""
from hardware import *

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
# Longer than "one time" lasts away from the screen, which the test shortens to 5 seconds.
time.sleep(8)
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

uninstall_test_app()

print(f"[PASS] permissions, the sandbox and uninstalling on {width}x{height}")
command("quit")
