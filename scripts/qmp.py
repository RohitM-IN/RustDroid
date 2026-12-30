"""Drives QEMU through QMP, for the boot tests that use the screen."""
import json
import pathlib
import socket
import struct
import sys
import time
import zlib

SCREEN = None
# The middle of the system bar's handle.
HANDLE = (360, 1404)
log = stream = None
width = height = 0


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


def fingers(phase, at):
    """Puts down, moves or lifts fingers on the touch screen: `at` maps each slot to pixels."""
    events = []
    for slot, position in at.items():
        event = {"type": phase, "slot": slot, "tracking-id": -1 if phase == "end" else slot + 1,
                 "axis": "x", "value": 0}
        events.append({"type": "mtt", "data": event})
        if phase != "end":
            for axis, value, size in zip("xy", position, (width, height)):
                data = dict(event, type="data", axis=axis, value=round(value * 32767 / (size - 1)))
                events.append({"type": "mtt", "data": data})
    command("input-send-event", events=events)


def connect(log_path, qmp_path):
    """Waits for the launcher, takes control of the machine and unlocks it."""
    global log, stream, width, height, SCREEN
    log = pathlib.Path(log_path)
    # Its own, as tests run side by side.
    SCREEN = pathlib.Path(f"{qmp_path}.ppm")
    wait_for("the launcher", logged("[LAUNCHER] shown"))
    connection = socket.socket(socket.AF_UNIX)
    connection.connect(qmp_path)
    stream = connection.makefile("rw")
    stream.readline()
    command("qmp_capabilities")
    width, height, _ = screenshot()
    unlock()


def unlock():
    """Swipes the lock screen away, once the logo has left."""
    wait_for("the system to be ready", logged("[BOOT] Successful"))
    time.sleep(2)
    save("lock")
    drag([(360, 1200), (360, 300)])
    wait_for("the screen to unlock", logged("[LOCK] unlocked"))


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


def count(text):
    return log.read_text(errors="replace").count(text)


def tap(x, y, expected):
    """Clicks and waits for the line that shows it had its effect."""
    before = count(expected)
    time.sleep(0.7)
    click(x, y)
    wait_for(expected, lambda: count(expected) > before)


