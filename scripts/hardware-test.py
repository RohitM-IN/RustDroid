#!/usr/bin/env python3
"""Drives QEMU through its monitor: presses a key and reads the screen back."""
import pathlib
import socket
import sys
import time

log, monitor_path, colour = pathlib.Path(sys.argv[1]), sys.argv[2], bytes.fromhex(sys.argv[3])
SCREEN = pathlib.Path("/tmp/rd-screen.ppm")


def wait_for(description, ready):
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        if ready():
            return
        time.sleep(0.5)
    sys.exit(f"[FAIL] timed out waiting for {description}")


def logged(text):
    return lambda: log.exists() and text in log.read_text(errors="replace")


wait_for("the screen to be painted", logged("[PROBE] display filled"))
monitor = socket.socket(socket.AF_UNIX)
monitor.connect(monitor_path)
SCREEN.unlink(missing_ok=True)
monitor.sendall(f"sendkey a\nscreendump {SCREEN}\n".encode())
# Linux key code 30 is A.
wait_for("the key press", logged("[PROBE] key 30 pressed"))
# The boot test also checks that services can call each other.
wait_for("a round of service calls", logged("[PROBE] ok #1:"))
wait_for("the screen dump", lambda: SCREEN.exists() and SCREEN.stat().st_size > 1000)

magic, size, depth, pixels = SCREEN.read_bytes().split(b"\n", 3)
width, height = map(int, size.split())
if magic != b"P6" or pixels != colour * (width * height):
    sys.exit(f"[FAIL] the screen is not the expected colour: first pixel {pixels[:3].hex()}")
print(f"[PASS] key press received; all {width}x{height} pixels painted")
monitor.sendall(b"quit\n")
