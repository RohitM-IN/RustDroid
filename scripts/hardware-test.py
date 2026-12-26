#!/usr/bin/env python3
"""Drives QEMU through QMP: presses a key, moves and clicks the pointer, reads the screen back."""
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


wait_for("the screen to be painted", logged("[PROBE] buffer shown"))
# The boot test also checks that services can call each other.
wait_for("a round of service calls", logged("[PROBE] ok #1:"))
connection = socket.socket(socket.AF_UNIX)
connection.connect(qmp_path)
stream = connection.makefile("rw")
stream.readline()
command("qmp_capabilities")

width, height, pixels = screenshot()
# The background, and on it the 200x120 buffer the probe drew, at 800,500.
expected = bytearray(colour * (width * height))
quarters = [["ff0000", "00ff00"], ["0000ff", "ffffff"]]
for row in range(120):
    line = b"".join(bytes.fromhex(c) * 100 for c in quarters[row // 60])
    at = 3 * ((500 + row) * width + 800)
    expected[at:at + len(line)] = line
if pixels != expected:
    wrong = next(i for i in range(len(pixels)) if pixels[i] != expected[i]) // 3
    fail(f"unexpected pixel at {wrong % width},{wrong // width}")

command("send-key", keys=[{"type": "qcode", "data": "a"}])
# Linux key code 30 is A.
wait_for("the key press", logged("[PROBE] key 30 pressed"))

# Half way across and a quarter of the way down, in the tablet's 0..32767 range.
move(16384, 8192)
x, y = 640, 200
for down in (True, False):
    command("input-send-event",
            events=[{"type": "btn", "data": {"down": down, "button": "left"}}])
wait_for("the click at the pointer's position", logged(f"[PROBE] click at {x},{y}"))


def pixel(pixels, column, row):
    at = 3 * (row * width + column)
    return pixels[at:at + 3]


def cursor_drawn():
    pixels = screenshot()[2]
    black, white = bytes(3), bytes([255] * 3)
    if pixel(pixels, x, y) != black or pixel(pixels, x + 1, y + 3) != white:
        return False
    # Away from the cursor nothing has changed.
    return all(pixel(pixels, *at) == colour
               for at in [(x - 1, y), (x, y - 1), (x + 20, y), (100, 100)])


wait_for("the cursor on screen", cursor_drawn)

# The cursor moves, and leaves nothing behind.
move(8192, 16384)
wait_for("the old cursor to go", lambda: pixel(screenshot()[2], x, y) == colour)

print(f"[PASS] key, pointer movement and click received; cursor drawn on {width}x{height}")
command("quit")
