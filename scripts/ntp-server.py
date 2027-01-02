#!/usr/bin/env python3
"""A time server for boot tests: answers with this computer's time, as many days ahead as said.
Usage: ntp-server.py PORT [DAYS]"""
import socket
import struct
import sys
import time

ERA = 2_208_988_800
AHEAD = 86_400 * int(sys.argv[2] if len(sys.argv) > 2 else 0)

server = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
server.bind(("127.0.0.1", int(sys.argv[1])))
while True:
    question, client = server.recvfrom(128)
    if len(question) < 48:
        continue
    now = time.time() + ERA + AHEAD
    stamp = struct.pack(">II", int(now), int(now % 1 * 2**32))
    # Version 4, from a server at stratum 2; the question's own stamp comes back.
    answer = bytes([0x24, 2]) + bytes(22) + question[40:48] + stamp + stamp
    server.sendto(answer, client)
