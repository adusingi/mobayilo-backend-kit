"""A slow mail provider for the end-to-end test (scripts/e2e-newsletter-fail.sh).

It answers each POST of the Mailpit send API after DELAY seconds: it waits, then
forwards the request to the real Mailpit and returns its answer. GET /livez answers
at once. Each forwarded request writes one line "sent <status>" to LOG.

Usage: python3 -I scripts/slow-mail.py PORT MAILPIT_URL DELAY LOG
It listens only on 127.0.0.1.
"""

import sys
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, MAILPIT, DELAY, LOG = int(sys.argv[1]), sys.argv[2], float(sys.argv[3]), sys.argv[4]


class Slow(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200 if self.path == "/livez" else 404)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        time.sleep(DELAY)
        forward = urllib.request.Request(
            MAILPIT + self.path,
            data=body,
            method="POST",
            headers={"Content-Type": self.headers.get("Content-Type", "application/json")},
        )
        try:
            with urllib.request.urlopen(forward, timeout=10) as answer:
                status, payload = answer.status, answer.read()
        except urllib.error.HTTPError as error:
            status, payload = error.code, error.read()
        with open(LOG, "a", encoding="utf-8") as log:
            log.write(f"sent {status}\n")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, *_):
        pass


ThreadingHTTPServer(("127.0.0.1", PORT), Slow).serve_forever()
