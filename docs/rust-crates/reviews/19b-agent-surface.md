---
type: Review
title: "Security review 19b: agent-surface (ticket 15)"
description: Independent attack on crates/agent-surface — access, MCP transport and header rules, input bounds, output quoting, views and testkit, reports and secrets — with 14 probes, a one-minute fuzz loop over handle, 48 mutations and a verdict.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:41:11+09:00" }
---

# Security review 19b: agent-surface

Branch `docs/review-19b` at `1ecb95d`. Scope: `crates/agent-surface` (ticket 15). I read
`crates/rate-limit` and `crates/api-tokens` only to see how a host combines them with
this crate; review 19a covers them. I wrote none of this code.

Method: I read every source file, the README, the CHANGELOG, `examples/serve.rs`, the
tests and ticket 15. I compared the MCP rules with the official specification text
(`docs/specification/2026-07-28/basic/transports/streamable-http.mdx` and
`2025-03-26/basic/index.mdx`, branch `main` of `modelcontextprotocol/modelcontextprotocol`).
I added one throwaway test file with 14 probes, ran it with `--nocapture`, and removed it.
A script applied 48 mutations one at a time, ran `cargo test -p agent-surface` and
restored each file. "Run" means that a probe or a mutation gave the output quoted.
"Reasoning" means that I did not run it. Toolchain: rustc 1.99.1.

## Gates

| Command | Result |
| --- | --- |
| `cargo test -p agent-surface` | Pass, 36 tests, 0 failed |
| `cargo clippy -p agent-surface --all-targets --all-features -- -D warnings` | Pass |
| Fuzz loop: 60 s of mutated JSON-RPC, REST and document requests (random bytes, `{`, `"`, `\u`, `9e999`, `\xff`), random method, path, `Origin` and modern headers, through `Registry::target` and `Registry::handle`, release build | 17 340 918 requests, no panic |

I did not run `cargo audit`, `cargo deny`, the wasm32 clippy, the conformance scripts or
a Worker.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `agent-surface` | **Accept after fixes** | No request runs a token tool without `Admission::Allowed`, and `target` names the tool that runs in every case that I tried (duplicate keys included). Fix M1 (reports skip real calls), M2 (the README origin makes the DNS-rebinding rule empty), M3 (`Request` `Debug` shows the token, against the README promise) and M4 (path and body name two records). The Low findings are documentation, quoting and test gaps. |

## Findings

### M1 — Medium — the report parser differs from the dispatcher: real calls give no report, ignored calls give "ok"

Place: `crates/agent-surface/src/mcp/usage.rs:17-29` and `:34-37`;
`crates/agent-surface/src/mcp/mod.rs:214-221`.

`usage::target` parses the body into a derived struct. Serde refuses a duplicate field of
a derived struct, so the parse fails and there is no report. The dispatcher and
`Registry::target` parse into `Value`, which keeps the last key, so the call runs. In
the other direction, `usage::target` reports a notification (no `id`) as a call with
outcome `ok`, but the dispatcher answers 202 and runs nothing, even under
`Admission::Unauthorized`.

Proof (run), `Admission::Allowed`:

- `{"jsonrpc":"2.0","id":1,"method":"ping","method":"tools/call","params":{"name":"save_item","arguments":{…id 7…}}}`
  → `target = Some("save_item")`, status 200, `structuredContent.created = true`,
  item 7 stored, `report = None`.
- The same with `"params":{},"params":{"name":"list_tags"}`, and with
  `"name":"list_tags","name":"save_item"` → the tool runs, `report = None`.
- `{"jsonrpc":"2.0","method":"tools/call","params":{"name":"save_item",…}}` (no id) →
  202, item not stored, `report = Some(Report { call: "save_item", outcome: "ok" })`;
  the same with `Admission::Unauthorized`.

Effect: a caller hides every MCP tool call (writes included) from the usage metrics and
from any audit or quota that a host builds on `Report`, and can add false "ok" calls of
any tool without a credential.

Fix: take the report from the values that the dispatcher used (return the call, the
client name and the outcome from `message`), not from a second parse. Give no report for
a notification, or give it the outcome `notification`. Optionally refuse a body with a
duplicate key at the top level and in `params`.

### M2 — Medium — with the README's origin, the DNS-rebinding rule accepts the attacker's origin

Place: `crates/agent-surface/src/mcp/origin.rs:22`; README step 3
(`crates/agent-surface/README.md:83`); module doc `src/mcp/mod.rs:13-15`.

The rule accepts an `Origin` that is equal to `Request::origin`. The README tells the host
to fill `origin` from the request URL, which comes from the `Host` header. In DNS
rebinding the browser sends `Origin: http://attacker.example:port` and
`Host: attacker.example:port`, so the two are equal.

Proof (run): `Request { origin: "http://rebind.attacker.example:8794", … }` with
`Origin: http://rebind.attacker.example:8794`, POST `tools/list` → 200, the full tool
list, `access-control-allow-origin: http://rebind.attacker.example:8794`. (The example
server is safe: it uses the fixed origin `http://127.0.0.1:<port>`.)

Effect: on a server that answers any `Host` (a local or intranet MCP server, a command
line that serves on loopback), a web page reads the public tools, and every tool when the
host trusts the network instead of a token. On Cloudflare Workers the `Host` must be a
routed name, so the effect there is none (reasoning).

Fix: README step 3: `origin` must be the configured public origin of the service, not one
built from `Host`; or the host must refuse an unknown `Host` first. Say this in "What the
host must do itself", and say in the module doc that the rule holds only with a trusted
`origin`.

### M3 — Medium — `Request` derives `Debug` and holds the `Authorization` header; the README says that the crate never sees a token

Place: `crates/agent-surface/src/http.rs:16` (`#[derive(Debug, …)]` on `Request`,
field `headers`); README `:121`.

README step 3 tells the host to copy all headers into `Request`, so the bearer token is
in it. The README says: "Log nothing secret: the crate never sees a token".

Proof (run): `format!("{:?}", Request::new("POST", ORIGIN, "/mcp").with_header("Authorization", "Bearer app_SECRETSECRETSECRET"))`
→ `Request { …, headers: [("Authorization", "Bearer app_SECRETSECRETSECRET")], body: [] }`.

Effect: a host that trusts the README and logs the request (`tracing::debug!(?request)`,
`{:?}` in a panic message or an error report) writes live API tokens to its logs.

Fix: a hand-written `Debug` that shows header names only (or redacts `authorization`,
`x-api-key`, `cookie`) and the body length; correct the README sentence.

### M4 — Medium — an `IdOrSlug` path parameter of a body tool does not stop a body `id` or `slug`

Place: `crates/agent-surface/src/rest/route.rs:84-93`.

`insert` checks only the key that it writes. For `ParamKind::IdOrSlug` the path writes
`slug` (or `id`), and the other key of the body stays. `testkit::check` accepts such a tool.

Proof (run): a throwaway registry with `PATCH /api/v1/notes/{id}` (`IdOrSlug`, token
tool, input `{ id?: u64, slug?: String, note: String }`); `testkit::check` → `Ok(())`.
`PATCH /api/v1/notes/hammer` with body `{"id":2,"note":"x"}` and `Admission::Allowed` →
200, and the backend gets `NoteInput { id: Some(2), slug: Some("hammer"), note: "x" }`.

Effect: path and body name two records. A host, proxy or audit log that decides or
records by the path (`hammer`) is misled, and a backend that prefers `id` writes record 2.

Fix: for `IdOrSlug`, refuse a body that has `id` or `slug` (400 "… comes from the path"),
or remove both keys before the path value goes in; add a test. In `testkit`, refuse a body
tool with an `IdOrSlug` path parameter, or document the rule.

### L1 — Low — `llms.txt` curl lines break, and run commands, when an example has an apostrophe; path values are not encoded

Place: `crates/agent-surface/src/views/llms.rs:107` (path value, not percent-encoded),
`:128` and `:139` (`'…'` around the URL and the body, no escaping).

Proof (run): a tool `GET /api/v1/titles/{title}` with example
`{"title":"it's $(echo INJECTED) 'x"}` gives
`curl -s 'https://x.test/api/v1/titles/it's $(echo INJECTED) 'x'`. With `curl -s`
replaced by `printf "ARG<%s>\n"`, bash prints `ARG<https://x.test/api/v1/titles/its>`,
`ARG<INJECTED>`, `ARG<x>`: the substitution ran. A body example `{"note":"It's fine"}`
gives `-d '{"note":"It's fine"}'`, which has an open quote. `testkit::check`
percent-encodes the path itself, so it accepts both.

Effect: the text is the registry author's, not the caller's, but an agent that copies
the example runs a broken or a different command.

Fix: percent-encode path values as `testkit` does; write each shell word with
`'` → `'\''`; add a test with an apostrophe and a space.

### L2 — Low (effect unproven) — the request origin goes into documents cached for an hour, and into a shell command

Place: `crates/agent-surface/src/serve.rs:65-79` (`cache-control: public, max-age=3600`,
no `Vary`); `src/views/llms.rs:33-40` (`claude mcp add … {origin}{mcp}` unquoted);
`src/mcp/methods.rs:91` (`websiteUrl`).

Proof (run): `GET /llms.txt` with `origin = "https://evil.example"` →
`cache-control: public, max-age=3600`, no `vary`, and links on `https://evil.example`.
`llms_txt("http://a$(touch${IFS}pwned).example")` gives
`` `claude mcp add --transport http catalog http://a$(touch${IFS}pwned).example/mcp` ``.
WHATWG URL parsing (Node `URL`) accepts the hosts `a$(id).example`, `` a`id`.example ``,
`a;id.example` and `x'y.example`, so `url.origin()` can return them.

Effect: unproven. A shared cache whose key does not hold the host (or a proxy that sets
`X-Forwarded-Host`) can serve one caller's origin to all callers for an hour: links to
another server and a shell command for agents. A Worker on a routed host does not get
such a `Host` (reasoning).

Fix: same as M2 (a configured origin); single-quote the URL in the `claude mcp add` line;
README: a cache must key on the host.

### L3 — Low — header values of the host go out without a CR/LF check

Place: `crates/agent-surface/src/rest/mod.rs:45-48`, `src/mcp/mod.rs:171-174`.

Proof (run): `Admission::Unauthorized { challenge: "Bearer\r\nSet-Cookie: a=b" }` → REST
and MCP answers carry `www-authenticate: "Bearer\r\nSet-Cookie: a=b"`.

Effect: none on a Worker, whose `Headers` refuse the value (the request fails); a host
that writes raw HTTP and builds the challenge from token data (for example an
`error_description`) splits the response. The origin is echoed only when it is on the
allowlist, the own origin or a loopback form with digits, so it cannot carry CR/LF
(run, see below).

Fix: refuse or strip control characters in `challenge` (and in `TokenHelp::challenge`
from `testkit`), or document it on `Admission::Unauthorized`.

### L4 — Low — MCP 2025-03-26 batches are refused, but the revision says MUST

Place: `crates/agent-surface/src/mcp/mod.rs:193-198`.

The 2025-03-26 base protocol says: "MCP implementations MAY support sending JSON-RPC
batches, but MUST support receiving JSON-RPC batches."

Proof (run): `[{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26",…}}]`
with `MCP-Protocol-Version: 2025-03-26` → 400, `-32600` "Batches are not supported".

Effect: a 2025-03-26 client that batches fails; no security effect.

Fix: support a batch when the era is legacy and the version is 2025-03-26 (each element
through the same path, with access per element), or stop advertising 2025-03-26 and say
so in the README.

### L5 — Low — `Mcp-Name` and `Mcp-Method` are checked only in the modern era, and only the first of two headers counts

Place: `crates/agent-surface/src/mcp/era.rs:28-41` and `:57-75`; `src/http.rs:66-72`.

The 2026-07-28 transport says: "Servers that process the request body MUST reject requests
where the values specified in the headers do not match the corresponding values in the
request body", so that "a load balancer routing on the header value" is not misled. It
also tells intermediaries not to trust these headers on older versions.

Proof (run): a legacy `tools/call` of `save_item` with `Mcp-Method: tools/call` and
`Mcp-Name: list_items` → 200, `save_item` ran. A modern call with two `Mcp-Name` headers
(`save_item`, then `list_items`) → 200; the first one counts.

Effect: a gateway in front of the crate that routes or limits by `Mcp-Name` (or by the
last header) is misled; a host that follows the README and uses `Registry::target` is not.

Fix: when `Mcp-Method` or `Mcp-Name` is present, check it in every era; refuse a request
that has more than one of these headers.

### L6 — Low — errors repeat caller text without a bound

Place: `crates/agent-surface/src/tool.rs:178`; `src/rest/mod.rs:112-115`;
`src/mcp/methods.rs:184-187`; `src/mcp/mod.rs:69`; `src/mcp/era.rs:61-67`.

Proof (run): `tools/call get_item` with `{"id": "A"×60000}` → a 60 159-byte result whose
text is `invalid_request: Invalid input: invalid type: string "AAAA…`. The name
`IGNORE PREVIOUS INSTRUCTIONS` comes back as `Unknown tool: IGNORE PREVIOUS INSTRUCTIONS. Tools: …`;
the REST 404 repeats the path. Serde errors show no internal type names beyond the
input fields and their types (run: `unknown field `extra`, expected `limit` or `tag``).

Effect: the caller gets only its own text back (no other user's data), but a tool error
can fill a model context with 64 KiB of the caller's text, and a log of error messages
holds caller input.

Fix: cut repeated values (for example 100 characters) in these messages.

### L7 — Low — the client name in reports is free caller text

Place: `crates/agent-surface/src/mcp/usage.rs:63-72`.

Proof (run): the names `'; DROP TABLE x; --` and `client-123456789` are kept as they are;
`a\u{202e}b\nc` becomes `abc`; 500 × `x` becomes 64 × `x`.

Effect: a caller writes any 64-character ASCII text into the host's metrics, with
unbounded distinct values, and a value that is unsafe in SQL or a dashboard query if the
host builds one by string.

Fix: README "Metrics": treat `client` as untrusted text, bind it as a parameter, and expect
any number of values (or keep only a host allowlist of known clients).

### L8 — Low — no test guards the output schemas, `Vary: Origin` and three routing details; `testkit::check` checks no view code

Place: `crates/agent-surface/src/views/openapi.rs:67`, `src/views/mod.rs:28`,
`src/mcp/mod.rs:89`, `src/rest/route.rs:85`, `src/serve.rs:41`, `src/rest/mod.rs:169`;
README step 2 ("no drift between the views").

Proof (run): these mutations pass every test of the crate: the OpenAPI success schema
replaced by `{"type":"string"}` (D03); MCP `outputSchema` replaced by
`{"type":"object"}` (D04); `vary: Origin` removed from MCP answers (G27); the all-digits
rule of `IdOrSlug` removed, so `+5` becomes id 5 (G29); `Registry::target` that returns a
tool for any method with `params.name` (G31); the REST body bound moved by one (G17, the
same bound in `build_input` still holds). Of 12 view mutations (UTCP method, URL, header,
auth, outputs; OpenAPI output, `in`; MCP output, hints; `llms.txt` auth and method; card
examples), `testkit::check` itself found none; the crate's shape tests found 10.

Effect: an output-schema regression ships unseen; strict MCP clients check
`structuredContent` against `outputSchema`. `testkit::check` protects a product's
registry data, not the views; the README wording suggests more.

Fix: tests for D03, D04, G27, G29 and G31; in `testkit`, compare the UTCP URL and method
with the REST binding and the output schema of every view; README: say what `check`
compares.

## Notes (no finding)

- **N1 — `Admission::Forbidden` in MCP refuses every method,** `tools/list` and `ping`
  too, and REST `Forbidden` refuses public tools. A host that follows step 4 gives
  `Forbidden` only when `target` names a tool, so this is consistent.
- **N2 — rate-limit and api-tokens.** Step 4 reads only `Authorization: Bearer …`;
  `api-tokens` also accepts lower-case `bearer` and `X-API-Key` (19a M1). With this crate
  that gives `Anonymous` for such a caller: public tools run, token tools get a 401. It is
  not a bypass here; the fix of 19a M1 should change step 4 too.
- **N3 — `+3` is a valid `Integer` query value** (`limit=%2B3` → 3, run): `u64::from_str`
  accepts a leading `+`. Harmless.
- **N4 — notification POSTs skip the modern header rules** (run: 202 without headers).
  The 2026-07-28 text says "header requirements for notification POSTs are not defined by
  this revision". Nothing runs.

## Attacks that did not work

All run unless marked reasoning.

- **Token tool without `Allowed`.** REST and MCP, legacy and modern, `Anonymous`,
  `Unauthorized`, `Forbidden`, `RateLimited`: no token tool ran. Mutations that remove the
  token rule in REST (G34) or MCP (G35), the REST and MCP `Forbidden` (G13, G14) or the
  rate-limit 404 rule (G19) are killed. `ToolDef::call` runs without a check by design
  (command line), as the README says.
- **`target` against the tool that runs.** Duplicate `name`, `method` and `params` keys
  (both use `Value`, the last key), `\u` escapes, HEAD (405, `None`), trailing slash
  (404, `None`), `/api/v1/%69tems` (404, `None`), `%31` (both `get_item`), `1%2F2` (both
  `get_item`, slug `1/2`), `/API/v1/items` and `/mcp/` (outside the surface, `None`), a
  batch (refused), a notification (nothing runs), a body over 64 KiB (413). In every case
  `target` named the tool that ran, or nothing ran.
- **Origin rule.** `null`, `http://localhost.evil.com`, `http://localhost:80@evil.com`,
  `http://[::1]evil`, `HTTP://LOCALHOST`, `http://localhost/`, `http://localhost:`,
  `http://127.1`, `http://[::ffff:127.0.0.1]`, `https://catalog.test:443`,
  `https://CATALOG.test`: 403 without CORS headers. `http://127.0.0.1:99999` is accepted
  (a port that no browser sends). The 403 without CORS (G20, G36) and the port rule (G02)
  are killed.
- **Modern header rules.** Missing `MCP-Protocol-Version`, `Mcp-Method` or `Mcp-Name`,
  a mismatch, the base64 form (`=?base64?bGlzdF90YWdz?=` matches `list_tags`), a modern
  header without `_meta`, an unknown legacy header, missing client capabilities: as the
  specification says; G03–G06 and G30 are killed. Statuses per era (G23, G24), legacy
  `initialize` only (G25), `serverInfo` in modern `discover` (G26), legacy version
  choice (G32) are killed. `ttlMs` and `cacheScope: public` are on `tools/list` and
  `discover` only, which are the same for every caller.
- **Ids.** `1.5`, `true`, `{}`, `2^64` → 400; `-1`, `2^53+1` and `""` are echoed exactly.
  A null id → 400 (G09, G10 killed).
- **Input.** 5 000 nested arrays → `-32700` "recursion limit exceeded", no panic; an id of
  `2^64` in a path is a 404 of the tool, not an overflow; `4294967296` for a `u32` → 400;
  unknown fields → `isError` result. The 64 KiB bound: 65 536 bytes pass in REST (201) and
  MCP (200), 65 537 bytes get 413 in both (G15, G16 killed).
- **CORS.** Token tools carry no CORS header (G21 killed); a preflight opens only public
  methods (G22 killed). A browser "simple" `POST` with `text/plain` to a token route
  cannot carry `Authorization`, so a host that follows step 4 (no cookie) gives
  `Anonymous` and the call gets a 401 (reasoning).
- **Path and query disagreement.** A body `id` that differs from an `Integer` path id → 400
  (G07 killed). Undeclared query parameters are ignored; a repeated one takes the first
  value in both REST and the views (reasoning).
- **Documents.** A rate limit refuses them (G18 killed); other refusals do not, which is
  right for public documents; `cache-control` is set (G28 killed). The token rule is in
  every view (G33 killed).
- **Reports.** Client name filter and length (G11, G12 killed); a large or rate-limited
  body has no argument in the report.

## Not checked

`cargo audit`, `cargo deny`, the wasm32 build, the conformance scripts against the
official schemas and SDKs (ticket 15 reports them), a deployed Worker and its cache, the
real behaviour of the `worker` crate `Headers` with CR/LF, and MCP clients other than the
probes above.
