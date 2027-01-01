"""The tokens of the test, and the calls of the tools in three ways."""
import hashlib
import json

from runtime import send, send_a_part, sql


def token(name):
    """A token of the test: `notes_` and 32 characters."""
    return "notes_" + name.ljust(32, "A")


def make_tokens():
    rows = [("write", "read write", "NULL"), ("read", "read", "NULL"), ("busy", "", "NULL")]
    rows += [("revoked", "write", "2"), ("publish", "publish write", "NULL")]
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


def save_slowly(call, key, client):
    """A `save_note` whose body stops after 100 bytes: the answer, or None."""
    _, path, _, headers, _ = call
    headers = {"Content-Type": "application/json", **headers, "CF-Connecting-IP": client}
    if key:
        headers["Authorization"] = f"Bearer {key}"
    return send_a_part(path, headers)


def notes():
    return sql("SELECT count(*) AS n FROM notes")[0]["n"]


def records(query):
    """A page of the records of `ana`, newest first."""
    return send("GET", f"/checks/activity?{query}").json["rows"]


def told(record):
    return tuple(record[key] for key in ("token_name", "tool", "interface", "outcome", "effect", "target"))


def publish(note):
    return "REST", "/api/v1/notes/publish", {"id": note}, {}, {}


WAYS = (rest, mcp, a2a)
