---
type: Review
title: "Review 25: agent-surface, tools callable by A2A messages"
description: Independent review of ticket 25 in agent-surface — the A2A 1.0 endpoint /a2a, the skill-call card extension, the rule for integral doubles, the JSON-RPC code moved from src/mcp/ to src/rpc/ and the testkit checks — with a byte-for-byte MCP and REST comparison against v0.5.0, the Python and JavaScript A2A SDK clients, 22 guard mutations and a verdict.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T17:44:00+09:00" }
---

# Review 25: agent-surface, tools callable by A2A messages

Branch `docs/review-25` at `2f85393`. Scope: `crates/agent-surface` as ticket 25 changed
it: the endpoint `/a2a` (`src/a2a/`), the JSON-RPC code that moved from `src/mcp/` to
`src/rpc/`, the card, `llms.txt`, `ToolDef::call`, the testkit checks, the README and the
CHANGELOG. `site/` is out of scope. I read
[ticket 25](../tickets/25-agent-surface-a2a.md), then
`git diff v0.5.0...HEAD -- crates/agent-surface Cargo.toml Cargo.lock deny.toml README.md`,
then the code as it is now, and the A2A 1.0.1 specification and `a2a.proto` myself. I
wrote none of this code.

Method: a throwaway test file in `crates/agent-surface/tests/` with its own registry
(tools with a `serde_json::Value` input, an untagged enum, an `f64` field, a token tool,
50 tools with 30-field schemas), run with `--nocapture` and then removed; the example
server of this branch and the example server of `v0.5.0` (built from `git archive` in a
temporary folder) on ports 8795 and 8796, stopped at the end; a Python script that sent
582 requests to both and compared status, headers and body; the client of `a2a-sdk`
1.4.1 (Python) and of `@a2a-js/sdk` 1.3.0 (JavaScript), each made from the card URL
only, installed in a temporary folder; a script that applied 22 guard mutations one at
a time and restored each file. "Run" means that a command gave the output quoted.
"Reasoning" means that I did not run it. Toolchain: rustc 1.99.1.

## Gates

| Command | Result |
| --- | --- |
| `cargo test -p agent-surface --all-features --locked` | Pass, 0 failed |
| `cargo clippy -p agent-surface --all-targets --all-features --locked -- -D warnings` | Pass |
| `cargo clippy --lib --target wasm32-unknown-unknown -p agent-surface -- -D warnings` | Pass |
| `cargo fmt --check -p agent-surface` | Pass |

I did not run `cargo test --workspace`, `cargo deny`, `cargo audit` or `conformance/check.py`
(it fetches schemas from outside; I ran the SDK clients myself instead).

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `agent-surface` | **Release after fixes** | No message runs a token tool without `Admission::Allowed`, `target` and the dispatcher agree on every body that I sent, and MCP and REST answer byte for byte as in 0.5.0. Fix H1 (an A2A call from the official Python SDK can run a tool with another integer than the client sent) and M1 (`testkit::check` refuses a correct registry whose example holds `1.0`), and the Low findings. |

## Findings

### H1 — High — a large integral double becomes another integer, and the tool runs with it

Place: `crates/agent-surface/src/a2a/message.rs:243` (`integral`), with `serde_json`
built without the feature `float_roundtrip` (no crate of the workspace enables it).

`integral` trusts that the double that `serde_json` parsed is the number that the client
wrote. Without `float_roundtrip`, `serde_json` parses some long decimal texts one unit
in the last place off. Between about 1.8·10^15 and 2^53 one unit is 1 or 0.5, so
`integral` turns the wrong double into a wrong integer, and an integer field accepts it.
Before the rule an integer field refused every double, as MCP still does.

Proof (run). The Python SDK writes an integer of a data part as a double:

```text
Part(data={'id': 9007199254740991, ...}) -> {"data": {"id": 9007199254740991.0, ...}}
```

The same input to the example server, at `/mcp` and at `/a2a`:

```text
MCP  get_item {"id":9007199254740991.0} -> isError: "invalid_request: Invalid input:
     invalid type: floating point `9007199254740990.0`, expected u64"
A2A  get_item {"id":9007199254740991.0} -> TASK_STATE_FAILED "not_found: No such item"
     (the tool ran)
Probe echo tool (Value input), A2A: {"v":9007199254740991.0} -> {"v":9007199254740990}
Probe: 24,938 of 200,212 integral doubles "N.0" below 2^53 parse to another double;
       the smallest is 1,801,503,814,106,415
```

Effect: a write tool called by an A2A client of the standard's SDK can act on another
record than the one named (an id or a microsecond timestamp above 1.8·10^15), with no
error.

Fix: enable `serde_json/float_roundtrip` for the crate, so that the parse is exact,
and add a test with `9007199254740991.0` and `4503599627370497.0`. The feature makes the
REST and MCP parse exact too; compare their answers again after the change.

### M1 — Medium — `testkit::check` refuses a correct tool whose example holds an integral float

Place: `crates/agent-surface/src/testkit/a2a.rs:98` (`s.input == want`).

`calls` compares the input that the endpoint reads (after `integral`) with the example
as JSON. `1.0` becomes `1`, and `serde_json` does not see `1` and `1.0` as equal.

Proof (run): a tool with `r: f64` and `EXAMPLE = {"r":1.0}`, a valid input in REST, MCP
and A2A:

```text
testkit::check -> Err(["ratio: the A2A example {\"skill\":\"ratio\",\"input\":{\"r\":1.0}}
calls ratio with {\"r\":1}, not ratio with {\"r\":1.0}"])
```

Effect: a host whose 0.5.0 example has a whole float fails its own testkit test after
the update, with a message that says that the call is wrong; the README says nothing
about it.

Fix: compare after the same rule (`integral(want)`), or check that the read input
parses as the tool input and equals the parsed example, not the JSON text.

### L1 — Low — a host's own `/a2a` route is taken over without a word

Place: `crates/agent-surface/src/serve.rs:21`; `crates/agent-surface/src/registry.rs`
(`Paths::DEFAULT.a2a`); README section "Update a host from 0.5.0".

Proof (run): in 0.5.0, `handle` gives `None` for `/a2a` and the host answers (the
example host: 404 for every method). On this branch `GET /a2a` is `Some(405)` and
`POST /a2a` a JSON-RPC answer. With `Paths::DEFAULT` there is no compile error. The
README tells a host to route `/a2a` to `handle`, but not that a host page or API at
`/a2a` stops working, nor that `Paths { a2a: …, ..Paths::DEFAULT }` moves the endpoint.
There is no way to turn the endpoint off: the card always lists it.

Effect: a host with its own `/a2a` loses it at the update and finds out from users.

Fix: one bullet in "Update a host from 0.5.0" (a host route at `/a2a` must move, or
`Paths::a2a` must move).

### L2 — Low — `testkit::check` accepts an A2A path that hides another view

Place: `crates/agent-surface/src/testkit/mod.rs:68` (`rules` checks tool routes, not
`Paths`).

Proof (run):

```text
Paths { a2a: "/.well-known/agent-card.json", .. } -> testkit Ok; GET of the card -> 405
Paths { a2a: "/mcp", .. } -> testkit Ok; the card lists https://p.test/mcp as JSONRPC 1.0;
  SendMessage there -> -32601 "Method not found: SendMessage"
```

Effect: a typo in a `Paths` literal removes the card or sends A2A clients to MCP, and
the check that should see drift says `Ok`.

Fix: `rules` refuses two equal paths in `Paths` and an A2A or MCP path under the API
prefix that a tool route uses.

### L3 — Low — the same bad input has two outcome codes in the report

Place: `crates/agent-surface/src/a2a/methods.rs:132` with `src/a2a/error.rs:78`.

Proof (run), `ratio` with `{"r":"x"}`:

```text
REST -> ("ratio", "invalid_request")   MCP -> ("ratio", "invalid_request")
A2A  -> ("ratio", "invalid_params")
```

Effect: a host that counts input errors by outcome splits one failure over two codes.

Fix: report `invalid_request` for `Failed::Input` at `/a2a` too (the JSON-RPC code can
stay `-32602`), or document the difference beside `Report::outcome`.

### L4 — Low — a JSON-RPC notification gets a reply

Place: `crates/agent-surface/src/a2a/mod.rs:108`.

Proof (run): a `SendMessage` body without `id` gets HTTP 200 with
`{"error":{"code":-32600,…},"id":null}`. JSON-RPC 2.0, section 4.1: "The Server MUST
NOT reply to a Notification", and A2A section 9 requires JSON-RPC 2.0. The ticket chose
this deliberately; `/mcp` answers 202 with no body.

Effect: a strict JSON-RPC client that sends a notification gets an unexpected body;
nothing runs, so no safety effect.

Fix: 202 or 204 with no body and no run, as at `/mcp`; or write the deviation in the
README.

### L5 — Low — `ListTasks` does not validate its filters

Place: `crates/agent-surface/src/a2a/methods.rs` (`list_tasks` reads only `pageSize`).

Proof (run): the JavaScript SDK sent `{"method":"ListTasks","params":{"status":"UNRECOGNIZED"}}`
and got 200 with an empty page. A2A 3.3.2: "Servers MUST validate all input parameters
before processing"; the example in section 6 refuses `historyLength=-5` and an unknown
`status`. Reasoning: `historyLength: -5` and a `pageToken` are also accepted.

Effect: a client with a bad filter is told that there are no tasks instead of being
told its error; small, because no task is ever kept.

Fix: refuse an unknown `status`, a negative `historyLength` and a non-empty `pageToken`
with `-32602`.

### L6 — Low — three guards have no test

Place: `crates/agent-surface/src/a2a/message.rs:156` (a text part must be a text),
`message.rs:217` (`input` must be an object), `crates/agent-surface/src/a2a/mod.rs:143`
(`target` refuses a body above 64 KiB).

Proof (run): with each guard turned off alone, every test of the crate passes. Without
the second one, `"input": [7, "plane", …]` reaches serde, which reads a sequence as a
struct (reasoning).

Effect: a later change can remove them without a red test.

Fix: one test each.

### L7 — Low — the card grows with every input schema and is built on each request

Place: `crates/agent-surface/src/views/card.rs:46` and `:73`.

Proof (run), 50 tools with 30 documented fields each:

```text
card 382,984 bytes, of which inputSchemas 367,941; MCP tools/list 388,385 bytes
build and serialize per GET: 1.5 ms (native, release), 16.9 ms (debug)
```

Effect: every anonymous card fetch costs the same CPU as a full `tools/list`; on a
Worker with a small CPU limit, a crawler that fetches the card is now a measurable
cost. The README gives only the six-tool number (5,811 bytes).

Fix: say it in the README risk "Discovery documents are built on each request", or
link to the MCP `inputSchema`s instead of copying them.

### L8 — Low, unproven — the release number

`Paths` gets a field and `Interface` a variant, both public and not `#[non_exhaustive]`:
a host that names every field or matches every variant does not compile. The CHANGELOG
says "Unreleased" and the workspace version is 0.5.0. A 0.5.1 would break `^0.5` hosts.
Unproven: I do not know which number the release will take.

Fix: release as 0.6.0, and say "breaking" in the CHANGELOG.

## Attacks that did not work

- **A token tool without `Admission::Allowed`** (run). Ten bodies, each with
  `Anonymous` and `Forbidden`: a plain call; a repeated `skill` key; a repeated `data`
  key; `sk\u0069ll`; a `null` data part before the real one; a text and a data kind in
  one part; two `message` keys; two `method` keys; no `id`; a skill name with a space.
  `target` named what the dispatcher ran every time (one parse, last key wins), and no
  token tool ran: 401, 403, `-32602`, `-32001` or `-32600`. Paths `/a2a/`, `/A2A`,
  `/a2a%2F`, `/%61%32a`: `handle` and `target` both `None`. `GET /a2a`: `target` names
  the tool, `handle` answers 405 and runs nothing. A query string changes nothing.
- **MCP and REST after the move** (run). 582 requests to v0.5.0 and to this branch:
  four eras, `initialize`, `tools/list`, calls with good, bad and float input, unknown
  tools and methods, `ping`, admissions (none, valid, invalid token), three origins,
  empty, broken, batch, `null` and oversized bodies (70,000 and 65,536 bytes),
  notifications, `id` of `null` and `1.5`, `jsonrpc` 1.0, array params, repeated `id`,
  control characters, five HTTP methods on `/mcp`, and 18 paths × 5 methods × 4 header
  sets on REST and the documents. 557 were the same bytes (status, headers, body); the
  25 others were `/a2a` (404 before), the card and `llms.txt`. `ToolDef::call` gives the
  same errors as before (the same tests pass).
- **The standard** (read, and run with both SDKs). `Task`, `TaskStatus`, `Artifact`,
  `Message`, `Part`, `SendMessageResponse` and `ListTasksResponse` have every REQUIRED
  field; enums are names; `ErrorInfo.metadata` has text values only; codes `-32001`,
  `-32003`, `-32004`, `-32005`, `-32009` and the capability rules of 3.3.4 hold; the
  version rule of 3.6 holds (header or query, `Major.Minor`, empty means 0.3); a
  client `contextId` comes back unchanged, which 3.4.1 allows.
- **The JavaScript SDK 1.3.0** (run), from the card URL only: success, integer and
  `1.0` input, a text message, an unknown skill (`-32602`), `sendMessageStream` (the
  client reads `streaming: false` and falls back to `SendMessage`), `getTask` and
  `cancelTask` (`-32001`), `listTasks` (empty page), `returnImmediately: true`.
- **The Python SDK 1.4.1** (run), from the card URL only: default, `streaming=True`,
  `polling=True` and `returnImmediately` all got the finished task; a push
  configuration got `PushNotificationNotSupportedError`.
- **The doubles rule, except H1** (run): `2.0` → `2`, `1e3` → `1000`, `-0.0` → `0`, and
  an untagged enum `Int | Float` reads `2.0` as `Int` at A2A and as `Float` at MCP. The
  README risk 9 states this ("A tool cannot tell `2.0` from `2`"). `9007199254740992.0`
  stays a double.
- **Errors and injection** (run): unknown skill, extra key, media type, version and
  method errors cut caller text at 100 characters. Caller text comes back only to the
  same caller; a `contextId` with an escape code and `NUL` is JSON-escaped; the report
  holds no caller text. The clarification repeats only host text (tool names and
  titles).
- **Browser** (run): `https://evil.example`, `null`, `http://localhost.evil.example` and
  `HTTP://LOCALHOST` got 403 on `POST` and on the preflight, with no CORS headers.
  Loopback and the own origin are allowed by design, as at `/mcp`; a `text/plain`
  simple request from them runs a public tool, and the crate reads no cookie.
  `Vary: Origin` and `cache-control: no-store` are on every JSON-RPC answer.
- **Resources** (run, release): a 60,174-byte request with a 60,000-byte `contextId` and
  a failing tool gave 120,421 bytes (the id twice); 15,000 doubles in one input took
  0.45 ms; a 108,115-byte body was refused in 3.5 µs; nesting depth 120 works.
- **Random identifiers** (run and read): 32 hex digits from 16 bytes; `getrandom` 0.4 with
  `wasm_js` builds and passes clippy for `wasm32-unknown-unknown` with no extra flags;
  the identifiers are made after the token check and before the tool runs; after the
  run, only serialization of a `RawValue` can fail.
- **testkit** (run): a registry of token tools only passes; a registry of no tools is
  refused.
- **README and CHANGELOG** (run): the card is 5,811 bytes and 1,519 bytes gzip, as
  written; the `curl` line of `llms.txt` works when pasted into a shell; the README
  message example is read as a call (of `get_book`, which the test registry does not
  have).
- **Mutations** (run): 22 guards turned off one at a time: 18 failed a test; 3 did not
  (L6); 1 was equivalent (an empty `A2A-Version` is refused by the parse of `Major.Minor`
  too).

## Not checked

- The random source at run time on a Worker or in a browser (only the wasm32 build).
- The Wasm size and the time per call with the endpoint; a deployed Worker.
- A2A clients other than the two SDKs above (Go, Java, .NET), and ProtoJSON input in
  `snake_case` names or with enums as numbers (reasoning: refused or ignored).
- `conformance/check.py` and `mcp_sdk.mjs` as written; `cargo deny`, `cargo audit`.
- A real upgrade of a published host; I proved the upgrade points with the example
  server and the probe registry only.
