"""Starts the Worker with `wrangler dev` (local mode: no account, no deployment) and sends
requests to it. Every file that it writes is under .wrangler/e2e, which git ignores."""
import contextlib
import http.client
import json
import os
import pathlib
import shutil
import signal
import socket
import subprocess
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORK = ROOT / ".wrangler/e2e"
# The pinned Wrangler of the starter (`npm ci` there).
WRANGLER = ROOT.parent / "worker-starter/node_modules/.bin/wrangler"
PORT = int(os.environ.get("E2E_PORT", "8791"))


def fresh():
    """An empty folder for this run."""
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir(parents=True)


def d1(*args):
    """`wrangler d1 ... --local` on the database of this run."""
    command = [WRANGLER, "d1", *args, "--local", "--persist-to", WORK / "state"]
    env = {**os.environ, "CI": "true"}
    done = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(f"wrangler d1 failed:\n{done.stdout}{done.stderr}")
    return done.stdout


def sql(text):
    """Runs SQL beside the Worker and gives the rows of the last statement."""
    return json.loads(d1("execute", "DB", "--json", "--command", text))[-1]["results"]


def port_is_open():
    with socket.socket() as probe:
        return probe.connect_ex(("127.0.0.1", PORT)) == 0


class Worker:
    """One `wrangler dev`; `limits=False` leaves out the rate-limit bindings, and then the
    Worker of the last build runs again."""

    def __init__(self, name, variables, limits=True):
        lines = (ROOT / "wrangler.jsonc").read_text().splitlines()
        config = json.loads("\n".join(l for l in lines if not l.strip().startswith("//")))
        config["vars"].update(variables)
        if not limits:
            del config["ratelimits"], config["build"]
        config["main"] = str(ROOT / config["main"])  # the file is in another folder
        self.config = WORK / f"{name}.json"
        self.config.write_text(json.dumps(config))
        self.log = WORK / f"{name}.log"
        if port_is_open():
            raise SystemExit(f"port {PORT} is in use; set E2E_PORT")
        command = [WRANGLER, "dev", "--config", self.config, "--port", str(PORT)]
        command += ["--inspector-port", "0", "--persist-to", WORK / "state"]
        command += ["--show-interactive-dev-session=false"]
        with self.log.open("w") as log:
            self.process = subprocess.Popen(
                command, cwd=ROOT, stdout=log, stderr=log, start_new_session=True
            )
        for _ in range(600):
            if port_is_open():
                return
            if self.process.poll() is not None:
                break
            time.sleep(0.2)
        self.stop()
        raise SystemExit(f"the Worker did not start:\n{self.log.read_text()[-3000:]}")

    def logged(self, text, times=1):
        """How many times `text` is in the log. wrangler writes a line a moment after the
        answer, so this waits at most five seconds for `times` lines."""
        for _ in range(50):
            if self.log.read_text().count(text) >= times:
                break
            time.sleep(0.1)
        return self.log.read_text().count(text)

    def stop(self):
        """Stops the Worker and its children."""
        for stop in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(self.process.pid, stop)
                self.process.wait(10)
            except ProcessLookupError:
                return
            except subprocess.TimeoutExpired:
                continue


@contextlib.contextmanager
def bare():
    """The Worker of the last build without `wrangler dev` (see bare.mjs)."""
    if port_is_open():
        raise SystemExit(f"port {PORT} is in use; set E2E_PORT")
    command = ["node", ROOT / "scripts/bare.mjs", str(PORT)]
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        if process.stdout.readline() != "ready\n":
            raise SystemExit("the Worker did not start without wrangler dev")
        yield  # leaving the block closes its input, and then it stops


class Answer:
    """The status, the headers and the body of one answer."""

    def __init__(self, response):
        self.status = response.status
        self.headers = response.getheaders()
        self.text = response.read().decode()

    def header(self, name):
        found = [value for key, value in self.headers if key.lower() == name]
        return found[0] if len(found) == 1 else (found or None)

    @property
    def json(self):
        return json.loads(self.text)


def send(method, path, body=None, headers=None, chunked=False):
    """One request. `chunked` sends the body without `Content-Length`."""
    connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    headers = dict(headers or {})
    if chunked:
        headers["Transfer-Encoding"] = "chunked"
        body = [body[i : i + 8192] for i in range(0, len(body), 8192)]
    try:
        connection.request(method, path, body, headers, encode_chunked=chunked)
        return Answer(connection.getresponse())
    finally:
        connection.close()


def send_a_part(path, headers, seconds=4):
    """Promises a body of 60,000 bytes, sends 100 and waits. None: no answer in `seconds`."""
    connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=seconds)
    try:
        connection.putrequest("POST", path)
        for name, value in {**headers, "Content-Length": "60000"}.items():
            connection.putheader(name, value)
        connection.endheaders(b" " * 100)
        return Answer(connection.getresponse())
    except TimeoutError:
        return None
    finally:
        connection.close()
