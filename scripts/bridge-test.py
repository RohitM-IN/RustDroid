#!/usr/bin/env python3
"""Drives the system with the developer tool, `rdb`, as someone at a computer would.
Usage: bridge-test.py LOG QMP-SOCKET, with RDB the tool and RD_APP a package to install."""
import os
import subprocess
import sys
import tempfile
import time

import qmp
from qmp import command, drag, logged, save, tap, wait_for

qmp.connect(sys.argv[1], sys.argv[2])


def rdb(*arguments, fails=False):
    ran = subprocess.run([os.environ["RDB"], *arguments], capture_output=True, text=True, timeout=60)
    if (ran.returncode != 0) != fails:
        qmp.fail(f"rdb {' '.join(arguments)}: {ran.returncode} {ran.stdout}{ran.stderr}")
    return ran.stdout + ran.stderr


def expect(text, found):
    if text not in found:
        qmp.fail(f"expected {text!r} in {found!r}")


wait_for("the system", logged("[BOOT] Successful"))
expect("RustDroid", rdb("info"))
expect("Installed com.example.tally 1", rdb("install", os.environ["RD_APP"]))
expect("com.example.tally  1  Tally", rdb("list"))
rdb("start", "com.example.tally")
wait_for("the application", logged("[TALLY] opened"))
rdb("stop", "com.example.tally")

# Two whole messages' worth and a little, there and back.
folder = tempfile.mkdtemp()
sent, received = os.path.join(folder, "sent.bin"), os.path.join(folder, "received.bin")
with open(sent, "wb") as file:
    file.write(bytes(range(256)) * 400)
rdb("push", sent)
expect("102400  sent.bin", rdb("ls"))
rdb("pull", "sent.bin", received)
with open(sent, "rb") as first, open(received, "rb") as second:
    if first.read() != second.read():
        qmp.fail("the file came back different")
rdb("push", sent, "../outside", fails=True)
rdb("pull", "/etc/passwd", received, fails=True)

expect("uid=", rdb("logcat"))
expect("Installed com.example.crash 1", rdb("install", os.environ["RD_CRASH"]))
rdb("start", "com.example.crash")
wait_for("the crash", logged("[SUPERVISOR] com.example.crash exited"))
time.sleep(1)
report = rdb("crashes")
# The error it caught, and then the panic: each with the stack that led there.
for part in ("com.example.crash reported: crash::Refused", "which Refused",
             "cause std::io::Error TimedOut", "com.example.crash exited", "version 1",
             "at src/main.rs:", "frame load_account (crash/src/main.rs:", "src/main.rs:"):
    expect(part, report)
# Neither what it printed nor the message it made while running.
for secret in ("sk-live", "9f8e7d6c", "signed in", "cannot go on", "the server refused"):
    if secret in report:
        qmp.fail(f"{secret!r} is in the report: {report!r}")
rdb("uninstall", "com.example.crash")
rdb("uninstall", "com.example.tally")
if "com.example.tally" in rdb("list"):
    qmp.fail("the application is still listed")

# Switched off in Settings, the device does nothing it is asked.
rdb("start", "settings")
time.sleep(2)
for _ in range(3):
    drag([(360, 1150 - 90 * step) for step in range(11)])
    time.sleep(1.5)
time.sleep(2)
tap(360, 1204, "[SETTINGS] page: About phone")
time.sleep(1.5)
save("bridge-about")
# The same crash is there to read on the device, and so is the log.
tap(360, 850, "[SETTINGS] page: Crash reports")
save("bridge-crashes")
tap(360, 200, "[SETTINGS] page: Crash report")
save("bridge-crash")
tap(64, 56, "[SETTINGS] page: Crash reports")
tap(64, 56, "[SETTINGS] page: About phone")
tap(360, 962, "[SETTINGS] page: System log")
save("bridge-log")
tap(64, 56, "[SETTINGS] page: About phone")
tap(360, 712, "[SETTINGS] debugging = off")
expect("switched off", rdb("list", fails=True))
print("[PASS] the developer tool installs, runs, copies and reads, until switched off")
command("quit")
