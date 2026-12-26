#!/usr/bin/env python3
"""Drives QEMU through QMP: uses the launcher, settings and the sketch app, and reads the screen."""
import json
import pathlib
import socket
import struct
import sys
import time
import zlib

log, qmp_path = pathlib.Path(sys.argv[1]), sys.argv[2]
SCREEN = pathlib.Path("/tmp/rd-screen.ppm")


def fail(message):
    sys.exit(f"[FAIL] {message}")


def wait_for(description, ready):
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        result = ready()
        if result:
            return result
        time.sleep(0.5)
    fail(f"timed out waiting for {description}")


def logged(text):
    return lambda: log.exists() and text in log.read_text(errors="replace")


def command(name, **arguments):
    stream.write(json.dumps({"execute": name, "arguments": arguments}) + "\n")
    stream.flush()
    while True:
        reply = json.loads(stream.readline())
        if "error" in reply:
            fail(f"QMP {name}: {reply['error']}")
        if "return" in reply:
            return


def screenshot():
    SCREEN.unlink(missing_ok=True)
    command("screendump", filename=str(SCREEN))
    magic, size, _, pixels = SCREEN.read_bytes().split(b"\n", 3)
    width, height = map(int, size.split())
    if magic != b"P6" or len(pixels) != 3 * width * height:
        fail("unreadable screen dump")
    return width, height, pixels


def move(x, y):
    axes = [("x", x), ("y", y)]
    command("input-send-event",
            events=[{"type": "abs", "data": {"axis": a, "value": v}} for a, v in axes])


wait_for("the launcher", logged("[LAUNCHER] shown"))
# The boot test also checks that services can call each other.
wait_for("a round of service calls", logged("[PROBE] ok #1:"))
connection = socket.socket(socket.AF_UNIX)
connection.connect(qmp_path)
stream = connection.makefile("rw")
stream.readline()
command("qmp_capabilities")

RED, GREEN, WHITE = bytes.fromhex("aa0000"), bytes.fromhex("00aa00"), bytes([255] * 3)
width, height, _ = screenshot()


def pixel(pixels, column, row):
    at = 3 * (row * width + column)
    return pixels[at:at + 3]


def save(name):
    """Keeps a PNG of the screen in dist/screens, for people to look at."""
    # The line that reports a change is logged before the screen shows it.
    time.sleep(1)
    pixels = screenshot()[2]
    rows = b"".join(b"\0" + pixels[3 * width * r:3 * width * (r + 1)] for r in range(height))
    chunk = lambda kind, data: (struct.pack(">I", len(data)) + kind + data
                                + struct.pack(">I", zlib.crc32(kind + data)))
    path = log.parent / "screens" / f"{name}.png"
    path.parent.mkdir(exist_ok=True)
    path.write_bytes(b"\x89PNG\r\n\x1a\n"
                     + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def inked(x, y, w, h, background):
    """How many pixels of an area differ from its background: a sign of drawn text."""
    pixels = screenshot()[2]
    return sum(pixel(pixels, c, r) != background
               for r in range(y, y + h) for c in range(x, x + w))


def shows(expected):
    """Waits until each listed position has its colour."""
    def ready():
        pixels = screenshot()[2]
        return all(pixel(pixels, *at) == value for at, value in expected.items())
    return ready


def click(x, y):
    # The tablet's range is 0..32767.
    move(round(x * 32767 / (width - 1)), round(y * 32767 / (height - 1)))
    for down in (True, False):
        command("input-send-event",
                events=[{"type": "btn", "data": {"down": down, "button": "left"}}])


# Flat spots on the two application icons, clear of their drawings.
ICONS = {(67, 780): bytes.fromhex("6d5bd0"), (229, 780): bytes.fromhex("c2417a"),
         (391, 780): bytes.fromhex("2f9e6b"), (553, 780): bytes.fromhex("d95b35")}
# A corner of the wallpaper away from both glows.
CORNER = (700, 1350)
# The middle of the system bar's handle, and its colour in each theme.
HANDLE = (360, 1404)
LIGHT_HANDLE = bytes.fromhex("1c1826")


def brightness(low, high):
    """Waits until the corner is that bright: dark and light themes differ widely."""
    return lambda: low <= sum(pixel(screenshot()[2], *CORNER)) <= high


if (width, height) != (720, 1440):
    fail(f"unexpected screen size {width}x{height}")
wait_for("the home screen", shows(ICONS))
wait_for("the dark theme", brightness(0, 150))
if inked(60, 160, 600, 160, pixel(screenshot()[2], 60, 160)) < 2000:
    fail("there is no clock")
save("launcher")

def button(down):
    command("input-send-event",
            events=[{"type": "btn", "data": {"down": down, "button": "left"}}])


def position(x, y):
    move(round(x * 32767 / (width - 1)), round(y * 32767 / (height - 1)))


def drag(points):
    position(*points[0])
    button(True)
    # Give each position time to arrive: the app is told only the latest one.
    for start, end in zip(points, points[1:]):
        for step in range(1, 9):
            time.sleep(0.05)
            position(*(a + (b - a) * step // 8 for a, b in zip(start, end)))
    time.sleep(0.2)
    button(False)


def home():
    click(*HANDLE)


PAPER, INK, RED = (bytes.fromhex(c) for c in ("fbf8f4", "1c1826", "e5484d"))

def count(text):
    return log.read_text(errors="replace").count(text)


def tap(x, y, expected):
    """Clicks and waits for the line that shows it had its effect."""
    before = count(expected)
    time.sleep(0.7)
    click(x, y)
    wait_for(expected, lambda: count(expected) > before)


def row(index, expected):
    tap(360, 336 + 120 * index, expected)


def back(expected):
    tap(80, 92, expected)


tap(117, 780, "[SETTINGS] opened")
# The network row's icon.
wait_for("the settings list", shows({(66, 336): bytes.fromhex("2f7dd1")}))
save("settings")
row(4, "[SETTINGS] page: Display")
row(0, "[SETTINGS] theme = light")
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
click(441, 780)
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
click(441, 780)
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
tap(279, 780, "[INFO] opened")
ask(NETWORK, DENY, "network-state", "[INFO] network: denied")
# Refused once: asking again puts the question again.
ask(NETWORK, ONCE, "network-state", "[INFO] network: granted")
tap(*HANDLE, "[APPS] home")
# Longer than "one time" lasts away from the screen.
time.sleep(65)
tap(279, 780, "[INFO] network: not allowed now")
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
tap(117, 780, "[SETTINGS] opened")
row(1, "[SETTINGS] page: Apps")
save("settings-apps")
row(0, "[SETTINGS] page: Device info")
save("settings-app")
row(2, "[SETTINGS] page: Storage space")
row(0, "[SETTINGS] storage-info = Allow")
save("settings-choice")
back("[SETTINGS] page: Device info")
back("[SETTINGS] page: Apps")
back("[SETTINGS] page: Settings")
row(2, "[SETTINGS] page: Permission manager")
row(0, "[SETTINGS] page: Network connections")
row(0, "[SETTINGS] page: Network connections")
row(2, "[SETTINGS] network-state = Deny")
tap(*HANDLE, "[SETTINGS] closed")
tap(279, 780, "[INFO] network: denied")
if count("[INFO] storage: granted") < 1:
    fail("the permission given in settings did not take effect")
tap(*HANDLE, "[APPS] home")

# An installed application sees almost nothing, and is ended by a call it may not make.
click(603, 780)
wait_for("the sandbox report",
         logged('[APP-PROBE] sandbox shows ["/app/app"]'))
wait_for("the sandbox to end it", logged("org.example.test exited (Signal(31))"))
if logged("[APP-PROBE] still running")():
    fail("a forbidden call returned")
wait_for("the rest of the system carrying on", shows(ICONS))

# Uninstall it.
tap(117, 780, "[SETTINGS] opened")
row(1, "[SETTINGS] page: Apps")
row(2, "[SETTINGS] page: Test")
save("settings-uninstall")
row(2, "[SETTINGS] uninstalled org.example.test")
tap(*HANDLE, "[SETTINGS] closed")
wait_for("its icon to go", lambda: pixel(screenshot()[2], 553, 780) != ICONS[(553, 780)])

print(f"[PASS] launcher, settings, permissions and sandbox on {width}x{height}")
command("quit")
