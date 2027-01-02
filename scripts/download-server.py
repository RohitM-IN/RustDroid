#!/usr/bin/env python3
"""The web server of the download boot test. Usage: download-server.py PORT

`/dropped.bin` is cut off half way the first time, and gives the rest to one who asks for it.
`/slow.bin` trickles for minutes."""
import http.server
import sys
import time

WHOLE = bytes(range(256)) * 4096 * 4
TAG = '"one"'


class Handler(http.server.BaseHTTPRequestHandler):
    dropped = False

    def do_GET(self):
        start = 0
        asked = self.headers.get("Range", "")
        if asked.startswith("bytes=") and self.headers.get("If-Range") == TAG:
            start = int(asked[6:].split("-")[0])
        self.send_response(206 if start else 200)
        if start:
            self.send_header("Content-Range", f"bytes {start}-{len(WHOLE) - 1}/{len(WHOLE)}")
        self.send_header("Content-Length", str(len(WHOLE) - start))
        self.send_header("ETag", TAG)
        self.end_headers()
        if self.path == "/slow.bin":
            for at in range(start, len(WHOLE), 4096):
                self.wfile.write(WHOLE[at:at + 4096])
                time.sleep(0.25)
        elif not Handler.dropped:
            Handler.dropped = True
            self.wfile.write(WHOLE[start:len(WHOLE) // 2])
        else:
            self.wfile.write(WHOLE[start:])

    def handle(self):
        try:
            super().handle()
        except ConnectionError:
            pass


print("[SERVER] serving", flush=True)
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
