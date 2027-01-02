#!/usr/bin/env python3
"""Boots RustDroid on this computer: screen in a window, sound on the speakers.

    run.bat                 boot (builds first if there is no system yet)
    run.bat --native        boot in QEMU's own window, without Docker's VNC
    run.bat --build         rebuild, then boot
    run.bat --no-sound      without sound
    run.bat --scale 75      a bigger window (percent; 50 unless said)
    run.bat -- ARGS         pass ARGS to rd-init

Needs Docker Desktop and TightVNC (or any VNC viewer, started by hand). For sound outside
Windows, ffplay.
With --native, QEMU 8.2 or newer for Windows is needed instead of a viewer; Docker still builds
the system and makes the disks ready. Exit by closing the window. QEMU names another copy of it.

Otherwise exit with Ctrl+A, then X. VNC_VIEWER names another copy of TightVNC.
"""
import argparse
import ctypes
import os
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAME = "rustdroid-run"
SCREEN_PORT, SOUND_PORT = 5999, 5998
FFPLAY = [
    "-nodisp", "-autoexit", "-loglevel", "quiet",
    "-fflags", "nobuffer", "-flags", "low_delay", "-probesize", "32",
    "-f", "s16le", "-ar", "44100", "-ch_layout", "stereo",
    f"tcp://127.0.0.1:{SOUND_PORT}",
]


def say(text):
    # A carriage return too: the machine's console may have the terminal in raw mode.
    print(f"[run] {text}", end="\r\n", flush=True)


def stop(why):
    say(why)
    sys.exit(1)


def quiet(*command):
    return subprocess.run(command, cwd=ROOT, capture_output=True).returncode == 0


def find_viewer():
    named = os.environ.get("VNC_VIEWER")
    places = [named] if named else [shutil.which("tvnviewer")] + [
        os.path.join(os.environ.get(base, ""), "TightVNC", "tvnviewer.exe")
        for base in ("ProgramFiles", "ProgramFiles(x86)")
    ]
    return next((p for p in places if p and os.path.isfile(p)), None)


def find_qemu():
    name = "qemu-system-x86_64"
    places = [os.environ["QEMU"]] if os.environ.get("QEMU") else [shutil.which(name)] + [
        os.path.join(os.environ.get("ProgramFiles", ""), "qemu", name + ".exe")
    ]
    return next((p for p in places if p and os.path.isfile(p)), None)


def fit_window(process, scale):
    """Gives QEMU's window the size --scale asks for: it would open as big as the screen allows.

    Until the size has held for a few seconds, as QEMU sets its own while the machine boots.
    """
    from ctypes import wintypes

    user = ctypes.windll.user32
    # So that sizes are in the screen's own pixels.
    user.SetProcessDPIAware()
    wanted = (720 * scale // 100, 1440 * scale // 100)
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def look(window, _):
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == process.pid and user.IsWindowVisible(window) and not found:
            found.append(window)
        return True

    held = 0
    deadline = time.monotonic() + 60
    while held < 25 and time.monotonic() < deadline and process.poll() is None:
        found.clear()
        user.EnumWindows(look, 0)
        if found:
            outer, inner = wintypes.RECT(), wintypes.RECT()
            user.GetWindowRect(found[0], ctypes.byref(outer))
            user.GetClientRect(found[0], ctypes.byref(inner))
            if (inner.right, inner.bottom) == wanted:
                held += 1
            else:
                held = 0
                # The same place; only the size changes, by the frame's share more than inside.
                user.SetWindowPos(
                    found[0], None, 0, 0,
                    wanted[0] + outer.right - outer.left - inner.right,
                    wanted[1] + outer.bottom - outer.top - inner.bottom,
                    0x0002 | 0x0004 | 0x0010)
        time.sleep(0.2)


def native(qemu, run, options):
    """Boots in this computer's QEMU what scripts/qemu.sh would boot in the container."""
    windows = os.name == "nt"
    # Held while the machine runs: the other way of starting one then finds it taken, and two
    # machines never write to one disk.
    with socket.socket() as taken:
        try:
            taken.bind(("127.0.0.1", SCREEN_PORT))
        except OSError:
            stop("A machine is already running: close it first.")
        arguments = ROOT / "dist" / "qemu.args"
        settings = {
            "RD_ARGS": "dist/qemu.args",
            # No port for the developer tool unless asked for, as tcp:127.0.0.1:5555.
            "RD_DEBUG": os.environ.get("RD_DEBUG", "none"),
            # Windows' own virtualisation where it is on, else emulation.
            "RD_ACCEL": "whpx tcg" if windows else "kvm tcg",
            # Unlike gtk, its window can be as narrow as a phone.
            "RD_SCREEN": "-display sdl",
            # Not dsound: with it, the machine's sound device fails as playing starts.
            "RD_AUDIODEV": "none,id=audio" if options.no_sound
            else "sdl,id=audio",
        }
        if options.no_window:
            settings["RD_SCREEN"] = "-display none"
        prepare = run + [part for name, value in settings.items() for part in ("-e", f"{name}={value}")]
        arguments.unlink(missing_ok=True)
        if subprocess.run(prepare + ["dev", "scripts/qemu.sh"] + options.init_args, cwd=ROOT).returncode:
            stop("The disks could not be made ready.")
        say("Booting. Close the window to exit.")
        # SDL's Direct3D renderer can lose its device and not get it back.
        environment = {"SDL_RENDER_DRIVER": "opengl", **os.environ} if windows else None
        process = subprocess.Popen(
            [qemu] + arguments.read_text().splitlines(), cwd=ROOT, env=environment)
        try:
            if windows and not options.no_window:
                fit_window(process, options.scale)
            return process.wait()
        except KeyboardInterrupt:
            return 130
        finally:
            process.kill()


def ensure_docker():
    if not shutil.which("docker"):
        stop("Docker is not installed: get Docker Desktop.")
    if quiet("docker", "info"):
        return
    say("Docker is not running; starting Docker Desktop...")
    if not (quiet("docker", "desktop", "start") and quiet("docker", "info")):
        stop("Docker did not start. Start Docker Desktop and try again.")


def ensure_free(port):
    with socket.socket() as probe:
        try:
            probe.bind(("127.0.0.1", port))
        except OSError:
            stop(f"Port {port} is taken. Is a machine already running? "
                 f"Close it, or run: docker rm -f {NAME}")


def serving():
    """Whether the screen is being served. Docker's port opens before anything is behind it."""
    try:
        with socket.create_connection(("127.0.0.1", SCREEN_PORT), timeout=1) as found:
            found.settimeout(1)
            return found.recv(12).startswith(b"RFB")
    except OSError:
        return False


def show(viewer, scale, done, started):
    while not done.is_set():
        if serving():
            if viewer:
                address = f"127.0.0.1::{SCREEN_PORT}"
                started.append(subprocess.Popen([viewer, address, f"-scale={scale}"]))
            else:
                say(f"No TightVNC found. Point a VNC viewer at 127.0.0.1:{SCREEN_PORT}.")
            return
        done.wait(0.2)


class WaveHeader(ctypes.Structure):
    """WAVEHDR of the Windows multimedia library."""

    _fields_ = [
        ("data", ctypes.c_char_p), ("length", ctypes.c_uint32), ("recorded", ctypes.c_uint32),
        ("user", ctypes.c_void_p), ("flags", ctypes.c_uint32), ("loops", ctypes.c_uint32),
        ("next", ctypes.c_void_p), ("reserved", ctypes.c_void_p),
    ]


class WaveOut:
    """The speakers on Windows, never more than QUEUE behind what arrives.

    ffplay queues a second or more of a live stream and does not catch up.
    """

    RATE, FRAME = 44100, 4
    # Bytes waiting at most, and the silence put before sound that starts: 200 and 60 ms.
    QUEUE, LEAD = 35280, 10584
    DONE = 1

    def __init__(self):
        self.library = ctypes.WinDLL("winmm")
        self.device = ctypes.c_void_p()
        # WAVEFORMATEX: PCM, two channels, 16 bits.
        form = struct.pack(
            "<HHIIHHH", 1, 2, self.RATE, self.RATE * self.FRAME, self.FRAME, 16, 0)
        # The default device, and no notices: the headers are looked at instead.
        if self.library.waveOutOpen(
                ctypes.byref(self.device), ctypes.c_uint(0xFFFFFFFF), form, None, None, 0):
            raise OSError("no sound device")
        self.queued = []

    def _call(self, function, header):
        getattr(self.library, function)(
            self.device, ctypes.byref(header), ctypes.sizeof(header))

    def _reap(self):
        while self.queued and self.queued[0].flags & self.DONE:
            self._call("waveOutUnprepareHeader", self.queued.pop(0))

    def _queue(self, data):
        header = WaveHeader(data=data, length=len(data))
        self._call("waveOutPrepareHeader", header)
        self._call("waveOutWrite", header)
        self.queued.append(header)

    def play(self, data):
        """Whole frames. Dropped if too much is waiting already."""
        self._reap()
        if not self.queued:
            self._queue(bytes(self.LEAD))
        if sum(h.length for h in self.queued) < self.QUEUE:
            self._queue(data)

    def close(self):
        self.library.waveOutReset(self.device)
        self._reap()
        self.library.waveOutClose(self.device)


def play_on_windows(done):
    try:
        speakers = WaveOut()
    except OSError as e:
        say(f"No sound: {e}")
        return
    while not done.is_set():
        try:
            with socket.create_connection(("127.0.0.1", SOUND_PORT), timeout=1) as found:
                found.settimeout(0.5)
                rest = b""
                while not done.is_set():
                    try:
                        data = found.recv(4096)
                    except TimeoutError:
                        continue
                    if not data:
                        break
                    data = rest + data
                    whole = len(data) - len(data) % WaveOut.FRAME
                    data, rest = data[:whole], data[whole:]
                    if data:
                        speakers.play(data)
        except OSError:
            pass
        # Docker's port closes at once until the machine is serving.
        done.wait(0.5)
    speakers.close()


def listen(player, done, started):
    # ffplay ends at once until the machine is sending, so it is started again.
    while not done.is_set():
        process = subprocess.Popen(
            [player] + FFPLAY, stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        started.append(process)
        process.wait()
        started.remove(process)
        done.wait(0.5)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--build", action="store_true", help="rebuild the system first")
    parser.add_argument("--native", action="store_true", help="run QEMU on this computer, in a window")
    parser.add_argument("--no-sound", action="store_true")
    parser.add_argument("--no-window", action="store_true", help="do not open a viewer")
    parser.add_argument("--scale", type=int, default=50, help="window size in percent of the 720x1440 screen")
    parser.add_argument("init_args", nargs="*", help="passed to rd-init")
    options = parser.parse_args()

    qemu = find_qemu() if options.native else None
    if options.native and not qemu:
        stop("QEMU not found: install it, or set QEMU to qemu-system-x86_64.")
    ensure_docker()
    ensure_free(SCREEN_PORT)
    run = ["docker", "compose", "run", "--rm"]
    if not sys.stdin.isatty():
        run.append("-T")

    built = all((ROOT / "dist" / f).is_file() for f in ("rustdroid-kernel", "rustdroid-initramfs.cpio.gz"))
    if options.build or not built:
        say("Building the system (the first time takes a long while)...")
        if subprocess.run(run + ["dev", "scripts/build.sh"], cwd=ROOT).returncode:
            stop("The build failed.")

    if options.native:
        return native(qemu, run, options)

    windows = os.name == "nt"
    player = None if options.no_sound else windows or shutil.which("ffplay")
    if not player and not options.no_sound:
        say("ffplay not found, so there will be no sound. Install FFmpeg to get it.")

    command = run + ["--name", NAME, "-e", "RD_VNC=1", "--publish", f"127.0.0.1:{SCREEN_PORT}:5900"]
    if player:
        ensure_free(SOUND_PORT)
        command += ["--publish", f"127.0.0.1:{SOUND_PORT}:{SOUND_PORT}", "dev", "scripts/qemu-sound.sh"]
    else:
        command += ["dev", "scripts/qemu.sh"]

    done = threading.Event()
    started = []
    viewer = None if options.no_window else find_viewer()
    threads = []
    if not options.no_window:
        threads.append(threading.Thread(target=show, args=(viewer, options.scale, done, started), daemon=True))
    if player:
        target, args = (play_on_windows, (done,)) if windows else (listen, (player, done, started))
        threads.append(threading.Thread(target=target, args=args, daemon=True))
    say("Booting. Exit with Ctrl+A, then X.")
    try:
        for thread in threads:
            thread.start()
        return subprocess.run(command + options.init_args, cwd=ROOT).returncode
    except KeyboardInterrupt:
        return 130
    finally:
        done.set()
        for process in list(started):
            process.terminate()
        for thread in threads:
            thread.join(timeout=2)
        # Left behind if this program was interrupted rather than the machine stopped.
        quiet("docker", "rm", "-f", NAME)


if __name__ == "__main__":
    sys.exit(main())
