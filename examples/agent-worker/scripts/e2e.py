"""The test of worker-host on the local Workers runtime, with the real bindings of D1 and
of the rate limits: `python3 examples/agent-worker/scripts/e2e.py`. It needs worker-build
and `npm ci` in examples/worker-starter; no Cloudflare account. Port: E2E_PORT (8791).
With names (`e2e.py database mail`) it runs only these parts; see `PARTS`."""
import concurrent.futures
import hashlib
import json
import sys
import time

sys.dont_write_bytecode = True
import mail_stub
import runtime
from runtime import send, sql

passed = 0
failures = []


def check(name, expected, actual):
    global passed
    if expected == actual:
        passed += 1
        print(f"ok   {name}")
    else:
        failures.append(name)
        print(f"FAIL {name}: expected {expected!r}, got {actual!r}")


def token(name):
    """A token of the test: `notes_` and 32 characters."""
    return "notes_" + name.ljust(32, "A")


def make_tokens():
    rows = [("write", "read write", "NULL"), ("read", "read", "NULL"), ("busy", "", "NULL")]
    rows.append(("revoked", "write", "2"))
    values = []
    for name, permissions, revoked in rows:
        digest = hashlib.sha256(token(name).encode()).hexdigest()
        values.append(f"('notes', 'ana', X'{digest}', 'notes_', '{name}', 1, {revoked}, '{permissions}')")
    columns = "app, principal, digest, hint, name, created_at, revoked_at, permissions"
    sql(f"INSERT INTO api_tokens ({columns}) VALUES {', '.join(values)}")


def rest(text, **options):
    return "REST", "/api/v1/notes", {"text": text}, {}, options


def mcp(text, **options):
    params = {"name": "save_note", "arguments": {"text": text}}
    body = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}
    headers = {"Accept": "application/json, text/event-stream", "MCP-Protocol-Version": "2025-06-18"}
    return "MCP", "/mcp", body, headers, options


def a2a(text, **options):
    part = {"data": {"skill": "save_note", "input": {"text": text}}}
    message = {"messageId": "1", "role": "ROLE_USER", "parts": [part]}
    body = {"jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": {"message": message}}
    return "A2A", "/a2a", body, {"A2A-Version": "1.0"}, options


clients = iter(range(1, 250))


def save(call, key=None, client=None):
    """Sends one `save_note`, from a new client address when none is given."""
    _, path, body, headers, options = call
    headers = {"Content-Type": "application/json", **headers}
    headers["CF-Connecting-IP"] = client or f"198.51.100.{next(clients)}"
    if key:
        headers["Authorization"] = f"Bearer {key}"
    return send("POST", path, json.dumps(body).encode(), headers, **options)


def notes():
    return sql("SELECT count(*) AS n FROM notes")[0]["n"]


WAYS = (rest, mcp, a2a)


def callers():
    """No token, a bad one, one without the permission, and a good one, in three ways."""
    for way in WAYS:
        name = way("")[0]
        answer = save(way("no"))
        check(f"{name}: no token", (401, 'Bearer realm="notes"'), (answer.status, answer.header("www-authenticate")))
        for kind, bad in (("unknown", token("other")), ("revoked", token("revoked")), ("malformed", "short")):
            answer = save(way("no"), bad)
            check(f"{name}: {kind} token", (401, 'Bearer error="invalid_token"'), (answer.status, answer.header("www-authenticate")))
        answer = save(way("no"), token("read"))
        missing = 'Bearer error="insufficient_scope", scope="write"'
        check(f"{name}: a token without the permission", (403, missing), (answer.status, answer.header("www-authenticate")))
    answer = send("GET", "/api/v1/notes", headers={"X-API-Key": "short", "CF-Connecting-IP": "203.0.113.3"})
    check("a malformed X-API-Key is refused too", 401, answer.status)
    check("no refused call saved a note", 0, notes())
    check("a refused token is not marked as used", None, sql("SELECT last_used_at FROM api_tokens WHERE name = 'revoked'")[0]["last_used_at"])
    for way in WAYS:
        answer = save(way("yes"), token("write"))
        check(f"{way('')[0]}: a good token saves", (200, True), (answer.status, '"text":"yes"' in answer.text))
    check("three notes of the owner of the token", [{"n": 3, "who": "ana"}], sql("SELECT count(*) AS n, principal AS who FROM notes GROUP BY principal"))
    used = sql("SELECT last_used_at FROM api_tokens WHERE name = 'write'")[0]["last_used_at"]
    check("last used is written, in seconds", True, used is not None and abs(used - time.time()) < 120)


def bodies():
    """A body above 64 KiB, with and without `Content-Length`, runs nothing."""
    before = notes()
    for way in WAYS:
        for chunked in (False, True):
            answer = save(way("x" * 70_000, chunked=chunked), token("write"))
            how = "without" if chunked else "with"
            check(f"{way('')[0]}: a large body {how} Content-Length", 413, answer.status)
    check("no large body saved a note", before, notes())
    answer = save(rest("y" * 60_000, chunked=True), token("write"))
    check("a body below the limit without Content-Length", 200, answer.status)
    echo = send("POST", "/checks/request?q=%20a&b=1", b"z" * 500_000, {"X-Test": "one"}, chunked=True).json
    check("a large body stops after the limit", 64 * 1024 + 1, echo["body_len"])
    check("the test sent no Content-Length", None, echo["content_length"])
    check("path, query and headers", ("/checks/request", "q=%20a&b=1", "one"), (echo["path"], echo["query"], echo["test_header"]))


def requests():
    """The real method, the configured origin, repeated headers, an empty answer."""
    for method in ("GET", "PROPFIND"):
        check(f"the method {method}", method, send(method, "/checks/request").json["method"])
    evil = {"Host": "evil.example", "CF-Connecting-IP": "203.0.113.1"}
    card = send("GET", "/.well-known/agent-card.json", headers=evil)
    check("the card has the configured origin", (True, False), ("https://notes.example.com/a2a" in card.text, "evil" in card.text))
    _, path, body, headers, _ = mcp("no")
    evil = {**headers, "Host": "evil.example", "Origin": "http://evil.example", "CF-Connecting-IP": "203.0.113.2"}
    check("a page with the Host of the request is refused", 403, send("POST", path, json.dumps(body).encode(), evil).status)
    check("a repeated header stays two headers", ["a=1", "b=2"], send("GET", "/checks/headers").header("set-cookie"))
    check("an answer without a body", 204, send("OPTIONS", "/llms.txt").status)


def database():
    """The values, the guards and the batch of worker_host::d1."""
    full, empty = send("GET", "/checks/values").json
    check("integer, text and bytes", {"kinds": "integer text blob", "number": 2**53 - 1, "text": "né 🙂", "bytes": [0, 127, 255]}, full)
    check("null", {"kinds": "null null null", "number": None, "text": None, "bytes": None}, empty)
    guards = send("GET", "/checks/guards").json
    expected = {
        "too_large": "D1: an integer parameter is too large",
        "changed_2": 2,
        "changed_0": 0,
        "failed": "D1: the statement failed",
        "one_of_0": None,
        "one_of_1": {"id": 11},
        "one_of_2": "D1: more than one row",
        "other_columns": "D1: a row has other columns",
        "after": [{"id": 11}, {"id": 12}],
    }
    for name, value in expected.items():
        check(f"d1: {name}", value, guards[name])
    expected = {"row_counts": [1, 1, 2], "changes": 1, "no_such_result": "D1: a result is missing", "bad": "D1: the statement failed", "stored": 2}
    check("a batch is whole or nothing", expected, send("GET", "/checks/batch").json)


def mail(worker):
    """Sent, not sent and unknown stay apart; the two slow ones end at the time limit."""
    unknown = "Unknown {{ reason: {} }}".format
    expected = {
        "ok": 'Accepted { provider_request_id: ProviderRequestId("stub-1") }',
        "reject": "Rejected { status: 400 }",
        "down": unknown("ProviderUnavailable"),
        "redirect": unknown("UnexpectedStatus"),
        "endless": unknown("ResponseTooLarge"),
        "cut": unknown("Network"),
        "slow": unknown("Timeout"),
        "stuck": unknown("Timeout"),
    }
    with concurrent.futures.ThreadPoolExecutor() as pool:
        answers = pool.map(lambda name: send("GET", f"/checks/mail/{name}").text, expected)
        for (name, outcome), answer in zip(expected.items(), answers):
            check(f"mail: {name}", outcome, answer)
    log = worker.log.read_text()
    check("mail: a log line for each stopped send", 2, log.count("mail: the send was stopped after 10000 ms"))
    check("a redirect is not followed", ["/api/v1/send"] * len(expected), mail_stub.Stub.seen)


def limits():
    """One request more than two whole periods can take must find the limit."""
    def until_limited(call, most):
        for _ in range(most):
            answer = call()
            if answer.status == 429:
                return answer.header("retry-after")
        return "never"

    # A client can write X-Forwarded-For, so it must not change the key.
    other = lambda: {"X-Forwarded-For": f"198.51.100.{next(clients)}"}
    read = lambda client="203.0.113.50": send("GET", "/api/v1/notes", headers={"CF-Connecting-IP": client, **other()})
    check("the limit without a token", "10", until_limited(read, 11))
    check("another client has its own limit", 200, read("203.0.113.51").status)
    for way in WAYS:
        # Each call has a new client address, so only the level of the token counts.
        check(f"{way('')[0]}: the limit of a token", "60", until_limited(lambda: save(way("no"), token("busy")), 41))
    flood = lambda: save(rest("no"), "short", client="203.0.113.60")
    check("the outer limit, also for malformed tokens", "60", until_limited(flood, 61))
    # Without an address all clients share one key.
    nobody = lambda: send("GET", "/api/v1/notes", headers={"CF-Connecting-IP": ""})
    check("requests without an address are limited together", "10", until_limited(nobody, 11))


def broken(worker):
    """A token table that is away is a 503, never an anonymous caller."""
    sql("ALTER TABLE api_tokens RENAME TO away")
    answer = send("GET", "/api/v1/notes", headers={"Authorization": f"Bearer {token('write')}", "CF-Connecting-IP": "203.0.113.70"})
    sql("ALTER TABLE away RENAME TO api_tokens")
    check("a failed token lookup", 503, answer.status)
    log = worker.log.read_text()
    check("its log line names the step", True, "caller: D1: the statement failed" in log)
    values = ("198.51.100.", "203.0.113.", "notes_", "secret-value", "ana", "api_tokens", "@example.com")
    check("no value is in the log", [], [value for value in values if value in log])


def no_bindings(variables):
    """A rate limit without its binding refuses everything."""
    before = notes()
    worker = runtime.Worker("no-limits", variables, limits=False)
    try:
        for way in WAYS:
            check(f"{way('')[0]}: no rate-limit binding", 503, save(way("no"), token("write")).status)
        check("no rate-limit binding: the log line", True, "rate limit: no binding RATE_LIMIT_OUTER" in worker.log.read_text())
    finally:
        worker.stop()
    check("no rate-limit binding: nothing is saved", before, notes())


PARTS = (callers, bodies, requests, database, mail, limits, broken)


def main():
    names = sys.argv[1:] or [part.__name__ for part in (*PARTS, no_bindings)]
    runtime.fresh()
    variables = {"MAIL_URL": mail_stub.start()}
    runtime.d1("migrations", "apply", "DB")
    make_tokens()
    worker = runtime.Worker("worker", variables)
    try:
        for part in PARTS:
            if part.__name__ in names:
                part(worker) if part in (mail, broken) else part()
    finally:
        worker.stop()
    if "no_bindings" in names:
        no_bindings(variables)
    print(f"{passed} checks passed, {len(failures)} failed")
    raise SystemExit(1 if failures else 0)


main()
