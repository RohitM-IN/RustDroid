#!/usr/bin/env python3
"""Serves what QEMU plays over TCP, as it plays it. Usage: sound-relay.py FIFO PORT

FIFO is where QEMU writes its WAV file. A listener gets the samples alone, from where the sound
has got to: signed 16-bit little endian, 44100 Hz, stereo. One listens at a time.

QEMU is never kept waiting: it would stop the whole machine. What a listener is too slow to take
is dropped, so that it does not fall further and further behind.
"""
import socket
import sys
import threading

HEADER = 44
# Bytes in a frame, and the most kept for a listener: about 100 ms.
FRAME, BACKLOG = 4, 17640
listener = None


def accept(server):
    global listener
    while True:
        found, _ = server.accept()
        found.setblocking(False)
        found.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, BACKLOG)
        if listener:
            listener.close()
        listener = found


server = socket.create_server(("0.0.0.0", int(sys.argv[2])))
threading.Thread(target=accept, args=(server,), daemon=True).start()
# Waits for QEMU to open the other end.
with open(sys.argv[1], "rb", buffering=0) as sound:
    header = HEADER
    waiting = bytearray()
    served = None
    while data := sound.read(4096):
        data, header = data[header:], max(header - len(data), 0)
        heard = listener
        if heard is not served:
            served = heard
            # A newcomer starts on a whole frame: what waits past the last one is kept.
            del waiting[: len(waiting) - len(waiting) % FRAME]
        waiting += data
        if not heard:
            del waiting[: len(waiting) - len(waiting) % FRAME]
            continue
        try:
            del waiting[: heard.send(waiting)]
        except BlockingIOError:
            pass
        except OSError:
            heard.close()
        if len(waiting) > BACKLOG:
            # Whole frames only, or left and right would change places.
            excess = len(waiting) - BACKLOG
            del waiting[: excess + -excess % FRAME]
