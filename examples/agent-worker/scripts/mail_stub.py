"""A mail provider with the API of Mailpit that answers by the name of the recipient."""
import http.server
import json
import threading
import time


class Stub(http.server.BaseHTTPRequestHandler):
    """`seen` holds the path of each request."""

    seen = []
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def answer(self, status, body=b"", headers=()):
        self.send_response(status)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        Stub.seen.append(self.path)
        self.answer(200, b'{"ID":"followed"}')

    def do_POST(self):
        Stub.seen.append(self.path)
        mail = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        name = mail["To"][0]["Email"].split("@")[0]
        accepted = b'{"ID":"stub-1"}'
        if name == "ok":
            self.answer(200, accepted)
        elif name == "reject":
            self.answer(400, b"{}")
        elif name == "down":
            self.answer(503)
        elif name == "redirect":
            self.answer(307, headers=[("Location", "/followed")])
        elif name == "cut":
            # A refusal whose body ends too early: it is not a sure "not sent".
            self.close_connection = True
            self.send_response(400)
            self.send_header("Content-Length", "100")
            self.end_headers()
            self.wfile.write(b"{}")
        elif name == "slow":
            time.sleep(12)
            self.answer(200, accepted)
        elif name in ("endless", "stuck"):
            self.close_connection = True
            self.send_response(200)
            self.end_headers()
            try:
                self.wfile.write(accepted[:5])
                self.wfile.flush()
                if name == "stuck":
                    time.sleep(12)
                for _ in range(200):
                    self.wfile.write(b" " * 4096)
                    self.wfile.flush()
                    time.sleep(0.1)
            except OSError:
                pass


class Server(http.server.ThreadingHTTPServer):
    """Says nothing when the Worker stops a send; the test wants that."""

    def handle_error(self, request, client_address):
        pass


def start():
    """Starts the stub on a free port and gives its URL."""
    server = Server(("127.0.0.1", 0), Stub)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_address[1]}"
