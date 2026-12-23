# /// script
# requires-python = ">=3.11"
# dependencies = [
#   "jsonschema==4.25.1",
#   "utcp==1.2.0",
#   "utcp-http==1.1.15",
#   "a2a-sdk==1.4.1",
#   "openapi-spec-validator==0.7.2",
# ]
# ///
"""Check the answers of the example server against the published schemas
and the official SDK types.

- MCP: every answer of the four revisions against the official
  `schema.json` of that revision (pinned commit).
- A2A: the agent card against the published `a2a.json` and as the
  protobuf `AgentCard` of the official Python SDK (unknown fields refused),
  with the fields that `a2a.proto` marks REQUIRED; then the client of the
  SDK, made from the card URL only, calls the endpoint, and each answer is
  checked against `a2a.json`.
- UTCP: the manual as `UtcpManual` of python-utcp, then real calls through
  the UTCP client and its HTTP protocol.
- OpenAPI: the document with openapi-spec-validator (3.1).

    uv run conformance/check.py http://127.0.0.1:8794
"""

import asyncio
import hashlib
import json
import sys
import urllib.error
import urllib.request

import jsonschema
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT7, DRAFT202012

MCP_COMMIT = "49de6d89bab9c4ab920fa613c419f6bc0a6d7770"
MCP_SCHEMA = "https://raw.githubusercontent.com/modelcontextprotocol/modelcontextprotocol/{}/schema/{}/schema.json"
# The bundled JSON Schema of a2a.proto; the v1.0.0 copy refers to files
# that it does not bundle, so the current copy is used (its hash is printed).
A2A_SCHEMA = "https://a2a-protocol.org/latest/spec/a2a.json"
MODERN = "2026-07-28"
LEGACY = ["2025-11-25", "2025-06-18", "2025-03-26"]
checked = 0


def fetch(url, data=None, headers=None, method=None):
    req = urllib.request.Request(url, data=data, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(req) as res:
            return res.status, dict(res.headers), res.read()
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read()


def schema(url):
    return json.loads(fetch(url)[2])


def validator(root, name):
    """A validator of the definition `name` of a bundled schema."""
    modern = "2020-12" in root.get("$schema", "")
    defs = "$defs" if "$defs" in root else "definitions"
    spec = DRAFT202012 if modern else DRAFT7
    registry = Registry().with_resource("urn:root", Resource.from_contents(root, default_specification=spec))
    cls = jsonschema.Draft202012Validator if modern else jsonschema.Draft7Validator
    return cls({"$ref": f"urn:root#/{defs}/{name}"}, registry=registry)


def expect(root, name, value, what):
    global checked
    errors = sorted(validator(root, name).iter_errors(value), key=str)
    if errors:
        raise SystemExit(f"FAIL {what}: not a {name}: {errors[0].message} at {list(errors[0].path)}")
    checked += 1


def rpc(base, body, headers=None):
    h = {"content-type": "application/json", "accept": "application/json, text/event-stream", **(headers or {})}
    status, _, raw = fetch(f"{base}/mcp", json.dumps(body).encode(), h, "POST")
    return status, json.loads(raw) if raw else None


def modern(base, method, params=None, extra=None):
    params = dict(params or {})
    params["_meta"] = {
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": "conformance", "version": "1"},
    }
    headers = {"MCP-Protocol-Version": MODERN, "Mcp-Method": method, **(extra or {})}
    if "name" in params:
        headers.setdefault("Mcp-Name", params["name"])
    return rpc(base, {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}, headers)


def check_mcp(base):
    root = schema(MCP_SCHEMA.format(MCP_COMMIT, MODERN))
    for method, name in [("server/discover", "DiscoverResultResponse"), ("tools/list", "ListToolsResultResponse"), ("ping", "JSONRPCResultResponse")]:
        status, body = modern(base, method)
        assert status == 200, (method, status, body)
        expect(root, name, body, f"{MODERN} {method}")
    expect(root, "Result", modern(base, "ping")[1]["result"], f"{MODERN} ping result")
    for args, error in [({"q": "saw"}, False), ({}, True)]:
        _, body = modern(base, "tools/call", {"name": "search_items", "arguments": args})
        expect(root, "CallToolResultResponse", body, f"{MODERN} tools/call")
        assert bool(body["result"].get("isError")) == error, body
    _, body = modern(base, "tools/list", extra={"Mcp-Method": "ping"})
    expect(root, "HeaderMismatchError", body, f"{MODERN} header mismatch")
    _, body = rpc(base, {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}, {"MCP-Protocol-Version": "2099-01-01"})
    expect(root, "UnsupportedProtocolVersionError", body, f"{MODERN} unsupported version")
    status, body = modern(base, "prompts/list")
    assert status == 404
    expect(root, "JSONRPCErrorResponse", body, f"{MODERN} unknown method")
    for version in LEGACY:
        root = schema(MCP_SCHEMA.format(MCP_COMMIT, version))
        resp = "JSONRPCResponse" if version == "2025-03-26" else "JSONRPCResultResponse" if "JSONRPCResultResponse" in root.get("$defs", root.get("definitions", {})) else "JSONRPCResponse"
        init = {"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "conformance", "version": "1"}}
        status, body = rpc(base, {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": init})
        assert status == 200 and body["result"]["protocolVersion"] == version, body
        expect(root, "InitializeResult", body["result"], f"{version} initialize")
        expect(root, resp, body, f"{version} initialize response")
        h = {"MCP-Protocol-Version": version} if version != "2025-03-26" else {}
        _, body = rpc(base, {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, h)
        expect(root, "ListToolsResult", body["result"], f"{version} tools/list")
        for args in [{"q": "saw"}, {}]:
            _, body = rpc(base, {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "search_items", "arguments": args}}, h)
            expect(root, "CallToolResult", body["result"], f"{version} tools/call")
        _, body = rpc(base, {"jsonrpc": "2.0", "id": 4, "method": "nope"}, h)
        err = "JSONRPCError" if "JSONRPCError" in root.get("$defs", root.get("definitions", {})) else "JSONRPCErrorResponse"
        expect(root, err, body, f"{version} unknown method")
    print(f"MCP: {checked} answers valid against the schemas of {MODERN}, {', '.join(LEGACY)}")


def check_a2a(base):
    from a2a.types import AgentCard
    from google.protobuf import json_format

    card = json.loads(fetch(f"{base}/.well-known/agent-card.json")[2])
    raw = fetch(A2A_SCHEMA)[2]
    expect(json.loads(raw), "AgentCard", card, "A2A agent card")
    message = json_format.ParseDict(card, AgentCard())  # refuses unknown fields
    for field in ["name", "description", "version", "capabilities", "default_input_modes", "default_output_modes", "skills"]:
        value = getattr(message, field)
        assert value or field == "capabilities" and message.HasField("capabilities"), f"A2A REQUIRED {field} is empty"
    for skill in message.skills:
        assert skill.id and skill.name and skill.description and list(skill.tags), f"A2A skill {skill.id}"
    digest = hashlib.sha256(raw).hexdigest()[:16]
    print(f"A2A: the card is a valid AgentCard ({len(message.skills)} skills; a2a.json sha256 {digest}…), strict protobuf parse")


async def check_a2a_calls(base):
    """The A2A client of the SDK, made from the card URL only."""
    import httpx
    from a2a.client import ClientConfig, create_client
    from a2a.client.errors import A2AClientError
    from a2a.types import GetTaskRequest, Message, SendMessageRequest
    from a2a.utils.errors import InvalidParamsError, TaskNotFoundError, VersionNotSupportedError
    from google.protobuf import json_format

    root = json.loads(fetch(A2A_SCHEMA)[2])
    answers = []

    async def keep(response):
        await response.aread()
        if response.request.url.path == "/a2a":
            answers.append(json.loads(response.content))

    async def client(headers=None):
        http = httpx.AsyncClient(headers=headers or {}, event_hooks={"response": [keep]})
        return await create_client(base, ClientConfig(httpx_client=http))

    async def send(c, parts):
        msg = json_format.ParseDict({"messageId": "conformance", "role": "ROLE_USER", "parts": parts}, Message())
        events = [e async for e in c.send_message(SendMessageRequest(message=msg))]
        assert len(events) == 1, events
        return json_format.MessageToDict(events[0])

    def call(skill, data):
        return [{"data": {"skill": skill, "input": data}}]

    async def refused(c, parts, error):
        try:
            await send(c, parts)
        except error as e:
            return str(e)
        raise AssertionError(f"{parts}: not refused with {error.__name__}")

    anonymous, token = await client(), await client({"Authorization": "Bearer test-token"})
    done = await send(anonymous, call("search_items", {"q": "saw"}))
    assert done["task"]["status"]["state"] == "TASK_STATE_COMPLETED", done
    assert done["task"]["artifacts"][0]["parts"][0]["data"]["items"][0]["slug"] == "saw", done
    failed = await send(anonymous, call("get_item", {"id": 99}))
    assert failed["task"]["status"]["state"] == "TASK_STATE_FAILED", failed
    assert failed["task"]["status"]["message"]["parts"][1]["data"]["error"]["code"] == "not_found", failed
    await refused(anonymous, call("get_item", {"id": "x"}), InvalidParamsError)
    help_ = await send(anonymous, [{"text": "what can you do?"}])
    assert "Skills:" in help_["message"]["parts"][0]["text"], help_
    assert "list_items" in await refused(anonymous, call("nope", {}), InvalidParamsError)
    assert "401" in await refused(anonymous, call("save_item", {"id": 9, "slug": "plane", "title": "Plane", "tags": []}), A2AClientError)
    saved = await send(token, call("save_item", {"id": 9, "slug": "plane", "title": "Plane", "tags": []}))
    assert saved["task"]["artifacts"][0]["parts"][0]["data"]["created"] is True, saved
    try:
        await anonymous.get_task(GetTaskRequest(id="any"))
        raise AssertionError("GetTask found a task")
    except TaskNotFoundError:
        pass
    old = await client({"A2A-Version": "0.3"})
    await refused(old, call("list_tags", {}), VersionNotSupportedError)
    for c in (anonymous, token, old):
        await c.close()
    assert len(answers) == 9, f"{len(answers)} of 9 calls reached /a2a"
    results = [a["result"] for a in answers if "result" in a]
    for result in results:
        expect(root, "SendMessageResponse", result, "A2A SendMessage result")
    for a in answers:
        data = a.get("error", {}).get("data", [])
        assert isinstance(data, list) and all("@type" in d for d in data), a
    print(f"A2A: the SDK client found {base}/a2a in the card; {len(answers)} answers ({len(results)} results valid against a2a.json): success, tool error, invalid input, text, unknown skill, token skill without and with a token, GetTask, wrong version")


async def check_utcp(base):
    from utcp.data.utcp_manual import UtcpManual
    from utcp.utcp_client import UtcpClient

    manual = json.loads(fetch(f"{base}/utcp")[2])
    UtcpManual.model_validate(manual)
    client = await UtcpClient.create(config={"manual_call_templates": [
        {"name": "catalog", "call_template_type": "http", "url": f"{base}/utcp", "http_method": "GET"}],
        "variables": {"catalog_CATALOG_TOKEN": "test-token"}})
    tools = await client.search_tools("", limit=50)
    names = sorted(t.name.split(".", 1)[1] for t in tools)
    assert names == ["get_item", "list_items", "list_tags", "rename_item", "save_item", "search_items"], names
    found = await client.call_tool("catalog.get_item", {"id": "saw"})
    assert found["data"]["id"] == 2, found
    page = await client.call_tool("catalog.list_items", {"limit": 2})
    assert len(page["data"]["items"]) == 2, page
    saved = await client.call_tool("catalog.save_item", {"body": {"id": 9, "slug": "plane", "title": "Plane", "tags": []}})
    assert saved["data"]["created"] is True, saved
    renamed = await client.call_tool("catalog.rename_item", {"id": 1, "body": {"title": "Mallet"}})
    assert renamed["data"]["title"] == "Mallet", renamed
    print(f"UTCP: the manual is a valid UtcpManual; {len(names)} tools; get, list, save and rename called")


def check_openapi(base):
    from openapi_spec_validator import validate

    validate(json.loads(fetch(f"{base}/api/v1/openapi.json")[2]))
    print("OpenAPI: valid 3.1 document")


if __name__ == "__main__":
    base = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8794").rstrip("/")
    check_mcp(base)
    check_a2a(base)
    asyncio.run(check_a2a_calls(base))
    asyncio.run(check_utcp(base))
    check_openapi(base)
    print("OK")
