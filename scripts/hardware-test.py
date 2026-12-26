#!/usr/bin/env python3
"""Drives QEMU through QMP: clicks two application windows and reads the screen back."""
import json
import pathlib
import socket
import sys
import time

log, qmp_path, colour = pathlib.Path(sys.argv[1]), sys.argv[2], bytes.fromhex(sys.argv[3])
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


wait_for("both application windows",
         lambda: all(logged(f"[APP {n}] window ready")() for n in "ab"))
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


# Window a is at 200,150 and b at 450,300, both 400x300. They overlap around 460,310.
wait_for("the windows and background on screen",
         shows({(210, 160): RED, (840, 590): GREEN, (100, 100): colour}))

# Clicking a raises it over b.
click(250, 200)
wait_for("a to get the click", logged("[APP a] pressed at 50,50"))
wait_for("a on top, with the click marked", shows({(460, 310): RED, (247, 197): WHITE}))

# Clicking b raises it again.
click(800, 550)
wait_for("b to get the click", logged("[APP b] pressed at 350,250"))
wait_for("b on top", shows({(460, 310): GREEN}))

# Where they overlap, only the upper window hears of it.
click(500, 350)
wait_for("b to get the overlap click", logged("[APP b] pressed at 50,50"))
if logged("[APP a] pressed at 300,200")():
    fail("the covered window received a click")

# Keys follow focus. Linux key code 30 is A.
command("send-key", keys=[{"type": "qcode", "data": "a"}])
wait_for("b to get the key", logged("[APP b] key 30"))
if logged("[APP a] key 30")():
    fail("an unfocused window received a key")

# Pressing the background removes focus, and draws the cursor there.
click(100, 100)
wait_for("b to lose focus", logged("[APP b] focused: false"))
wait_for("the cursor", shows({(100, 100): bytes(3), (101, 103): WHITE}))

print(f"[PASS] stacking, focus and input routing between two windows on {width}x{height}")
command("quit")
