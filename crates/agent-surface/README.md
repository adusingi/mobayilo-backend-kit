---
type: Guide
title: agent-surface
description: One tool registry, every agent interface — each tool is defined once, and REST dispatch, OpenAPI 3.1, MCP over stateless Streamable HTTP, A2A 1.0 over JSON-RPC with its agent card, a UTCP 1.0 manual and llms.txt are generated from it.
tags: [rust, mcp, utcp, a2a, openapi, cloudflare-workers]
---

# agent-surface

Maintained by adusingi. AI tools wrote much of the code.

A product defines each tool once: a name, a title, a description for agents, a typed
input and output (serde and `schemars`), a REST binding, who may call it, what it does to
the world, tags, an example and a handler. Every agent interface is a pure function of
that list and of the origin that the host configures:

| View | Where (default path) |
| --- | --- |
| REST dispatch, `{ "success": true, "data": … }` envelope | `/api/v1/…` |
| OpenAPI 3.1 | `/api/v1/openapi.json` |
| MCP, stateless Streamable HTTP, revisions 2026-07-28, 2025-11-25, 2025-06-18, 2025-03-26 (no batches, see "Risks you accept") | `/mcp` |
| A2A 1.0, JSON-RPC binding: a message names a tool, the answer is a finished task (see "Call a tool over A2A") | `/a2a` |
| UTCP 1.0 manual (HTTP call templates on the REST routes) | `/utcp` |
| A2A 1.0 agent card (skills = tools; lists `/a2a`) | `/.well-known/agent-card.json` |
| `llms.txt` | `/llms.txt` |

The crate does no I/O: no `worker` crate, no HTTP client, no clock, no token lookup, no
counter. It builds for `wasm32-unknown-unknown` with no feature flag. The host copies its
request into `Request`, decides about the caller (`Admission`), calls
`Registry::handle`, sends the `Response` and writes the `Report` to its metrics.

## Define the tools

```rust
use agent_surface::{Access, Effects, Param, ParamKind, Registry, Rest, Tool, ToolDef, ToolError};

/// The product's backend: one method per tool. Made for each request, so it
/// can hold what depends on the caller (for example a page limit).
pub trait Library {
    fn book(&self, id: u64) -> Result<Book, ToolError>;
}
type B = dyn Library; // `dyn Library + 'static`: use the alias everywhere

pub struct GetBook;
impl Tool<B> for GetBook {
    const NAME: &'static str = "get_book";
    const TITLE: &'static str = "Get a book";
    const DESCRIPTION: &'static str = "Get one book by its numeric id. …";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::get("/api/v1/books/{id}", &[ID], &[]);
    const EFFECTS: Effects = Effects::READ;
    const TAGS: &'static [&'static str] = &["books"];
    const EXAMPLE: &'static str = r#"{"id":42}"#;
    type Input = GetBookInput;   // Deserialize + JsonSchema, deny_unknown_fields
    type Output = Book;          // Serialize + JsonSchema
    async fn call(backend: &B, input: GetBookInput) -> Result<Book, ToolError> {
        backend.book(input.id)
    }
}

pub static TOOLS: [ToolDef<B>; 1] = [ToolDef::of::<GetBook>()];
pub static REGISTRY: Registry<B> = Registry::new(SERVICE, &TOOLS);
```

`Service` holds the name, title, version, summary, instructions for agents, the
provider and links, `TokenHelp` (how to get a token, the UTCP variable, the 401
challenge) and the `Paths` (`Paths::DEFAULT` gives the table above). A complete
registry with six tools is `tests/common/registry.rs`.

Rules that the views rely on: an input type refuses unknown fields
(`#[serde(deny_unknown_fields)]`); a body tool with path parameters has an input without
`$defs` (flat fields); a query or path parameter has the name of its input field
(`ParamKind::IdOrSlug` fills `id` or `slug`). The path alone names the record of an
`IdOrSlug` route: a body or query that also has `id` or `slug` is a 400. So the
OpenAPI and UTCP body of such a route has neither `id` nor `slug`, and the `llms.txt`
example puts the `id` or `slug` of the example in the path only.

## Use it in a Worker with D1

1. **Registry.** Define the tools and the `REGISTRY` static as above, in a crate without
   `worker` types, so that tests and a command line can use it too.
2. **Test.** Add `agent-surface = { …, features = ["testkit"] }` to `[dev-dependencies]`
   and one test: `agent_surface::testkit::check(&REGISTRY).unwrap();`. It checks:
   - names (unique, 1 to 64 of `a-z`, `0-9`, `_`), unique method and path pairs under
     the API prefix, titles and descriptions, path parameters in their paths; the token
     variable is a shell variable name when a tool needs a token;
   - examples: they parse as the input, and the REST router turns the `curl` line of
     `llms.txt` (method, URL and body, as the shell reads them) back into it;
   - schemas: self-contained objects, every `$ref` resolves, no number format that
     clients refuse, no `$defs` in a body tool with path parameters;
   - views: all five list the same tools in the same order; the MCP input schema; the
     UTCP arguments against the OpenAPI parameters (type, description, required) and
     the UTCP body against the OpenAPI body; body and path parameters are the input;
     the output schema in OpenAPI (200, and 201 for `JsonCreated`), MCP and UTCP; the
     UTCP method and URL against the REST binding; the token rule in UTCP, the card and
     OpenAPI;
   - A2A: the card lists `/a2a` as its one interface; the `skill-call/v1` extension
     holds the MCP input schema of every tool; the example of every skill and the A2A
     example of `llms.txt` are read by the code of the endpoint as a call of the tool
     with its example input.

   It does not check the hints, the examples of parameters, or the text of `llms.txt`
   beyond one section per tool and the A2A example; the crate's tests do.
   Steps 3, 4 and the response of step 6 exist in
   [`worker-host`](../worker-host/README.md) for a Cloudflare Worker: `caller::caller`,
   `surface::request` and `surface::response`. Its README has the whole handler. The text of
   these steps is for a host of another kind, or for a handler of your own.
3. **Request.** In the `fetch` handler, refuse a `Content-Length` above
   `MAX_BODY_BYTES` (64 KiB) before you read the body. Build
   `Request { method: req.inner().method(), origin: ORIGIN.into(), path: url.path(),
   query: url.query().unwrap_or(""), headers, body }`. `ORIGIN` is the configured public
   origin of the service (for example `https://catalog.example.com`, from a Worker
   variable), never a value built from the request URL or its `Host` header: the origin
   rule of `/mcp` and `/a2a` against DNS rebinding holds only with a trusted origin, and the views
   put this origin in their links and commands. Pass the real method: `req.method()`
   of the `worker` crate turns an unknown method into `GET`.
4. **Caller.** Rate-limit the client and read its token with `rate-limit` and
   `api-tokens`, and map the outcome to `Admission`. Give the parse result of
   `from_headers` to `admit` as it is (see the `rate-limit` README, step 4).

   ```rust
   use agent_surface::Admission;
   use api_tokens::sql::{self, ActiveToken};
   use api_tokens::{PresentedToken, TokenFormat};
   use rate_limit::{Admitted, ClientKey, Counter, Denied, TokenKey, admit};

   /// The challenge for a token that is malformed, unknown or revoked.
   const INVALID_TOKEN: &str = "Bearer error=\"invalid_token\"";

   /// The lookup of `admit`: the active token of this app with this digest.
   async fn find_token(
       store: &Store,
       presented: PresentedToken,
   ) -> Result<Option<(TokenKey, ActiveToken)>, StoreError> {
       let find = sql::find_active(APP, &presented)?;
       let Some(row) = store.first_row(&find.statement()).await? else {
           return Ok(None);
       };
       let active = find.accepted(row)?;
       Ok(Some((TokenKey::new(&active.id().to_string()), active)))
   }

   /// The caller of one request, from the raw values of its headers: the
   /// `Admission` for `handle` and, for a token, its row. `Err`: the lookup
   /// failed; answer 503 yourself.
   async fn caller(
       counter: &impl Counter,
       store: &Store,
       format: &TokenFormat,
       address: Option<&str>,
       authorization: Option<&str>,
       x_api_key: Option<&str>,
   ) -> Result<(Admission, Option<ActiveToken>), StoreError> {
       let client = ClientKey::from_address(address);
       let presented = format.from_headers(authorization, x_api_key);
       let admitted = admit(counter, &LEVELS, &client, presented, async |token| {
           find_token(store, token).await
       })
       .await;
       Ok(match admitted {
           Ok(Admitted::Anonymous) => (Admission::Anonymous, None),
           Ok(Admitted::Token(active)) => (Admission::Allowed, Some(active)),
           Err(Denied::Limited(refusal)) => {
               let retry_after_secs = refusal.retry_after_secs();
               (Admission::RateLimited { retry_after_secs }, None)
           }
           Err(Denied::UnknownToken) => {
               let challenge = INVALID_TOKEN.to_owned();
               (Admission::Unauthorized { challenge }, None)
           }
           Err(Denied::Lookup(error)) => return Err(error),
       })
   }
   ```

   `LEVELS` are the levels of step 2 of the `rate-limit` README, and `counter` is the
   counter of its step 3. `address` is the value of `CF-Connecting-IP`; `authorization` and
   `x_api_key` are the raw values of `Authorization` and `X-API-Key`. `Store` is the
   host's D1 adapter, as in the `rate-limit` README. A malformed, unknown or revoked key
   is a 401 for every tool, public ones too. Here `Allowed`
   means only that the token is active. When a token may call only some tools, ask
   `REGISTRY.target(&request)` for the tool and give `Admission::Forbidden` for the
   others: the section "Permissions" of the `api-tokens` README has this step as tested
   code; `target` names the tool of a REST route, of an MCP `tools/call` and of an
   A2A `SendMessage`. Read no cookie here: the MCP and A2A endpoints answer any browser
   origin that they allow, so a cookie session would let pages act for the user.

   `tests/readme_host` compiles this code against `api-tokens` and `rate-limit` (both
   dev-dependencies; the crate has no dependency on them) and checks that this block is
   equal to it. It runs `save_item` through REST and MCP `tools/call` for an anonymous
   caller, an active key, a revoked key, a malformed key, and a caller over the outer
   limit and over the token limit.
5. **Backend.** Build the backend for this request over the `D1Database` binding, with
   what depends on the caller (limits, the owner of a token).
6. **Dispatch.** `let cx = Context { backend: &backend, admission: &admission,
   allowed_origins: &origins };` then `match REGISTRY.handle(&request, &cx).await`.
   `None`: the path is not part of the agent surface; answer it yourself (pages,
   sign-in, non-tool routes). `Some(answer)`: copy `answer.response` (status, headers,
   body) into a `worker::Response`.
7. **Metrics.** When `answer.report` is `Some`, write it (for example one Analytics
   Engine data point: `call`, `interface`, `outcome`, `client`) with `ctx.wait_until`,
   so that a failing binding never changes the answer. `call`, `interface` and
   `outcome` come from the registry and the crate. `client` is free text of the caller
   (printable ASCII, at most 64 bytes): treat it as untrusted, bind it as a parameter
   in a query (never build a query string from it), and expect any number of distinct
   values, or keep only the names of a host allowlist of known clients.
8. **Origins.** `allowed_origins` are extra browser origins for `/mcp` and `/a2a` (for
   example a hosted inspector), from a Worker variable. The own origin (`Request::origin`, the
   configured origin of step 3) and loopback origins are always allowed.

## What the host must do itself

- Resolve the caller: token lookup, expiry, scopes, and the rate limit. The crate
  counts nothing and trusts the `Admission` that it gets.
- Refuse a large body before reading it; the crate refuses one above 64 KiB only after
  the host has read it.
- Pass the real method, the configured public origin (never one from `Host`) and the
  raw query string.
- Put a shared cache in front of the documents only if its key holds the host: they
  are `public, max-age=3600` and their links use `Request::origin`.
- Check domain rules in the backend: `schemars` limits (`range`, `length`) are in the
  schemas but serde does not enforce them.
- Serve routes that are not tools (a file download, token introspection) before
  `Registry::handle`; they do not appear in the OpenAPI document.
- Run OAuth, if MCP clients must get tokens by themselves: the crate only sends the
  `WWW-Authenticate` challenge that `TokenHelp` or `Admission::Unauthorized` gives.
- Log nothing secret. The `Request` holds the `Authorization` header; its `Debug` form
  shows the header names, the query names and the body length, never a value. The
  `Debug` form of a `Response` shows the body length only, because a tool output can
  hold a secret. A `Report` holds no argument. Error messages repeat at most 100
  characters of the caller's text (then `… [cut]`), and every header value loses its
  control characters, a challenge of the host included.

## Move an existing product

- **A public Worker** (read tools only). Replace the product's registry module with
  `Tool<B>` impls (`const SCOPE` becomes `const ACCESS: Access = Access::Public`) and
  the `mcp`, `agents`, `openapi` and REST modules with one `Registry::handle` call;
  give `Admission::RateLimited` or `Anonymous`. The UTCP header is now
  `X-Agent-Surface: utcp`; usage metrics read `Report::interface`. Keep the product's
  `testkit::check` test and its own tests of the backend.
- **A Worker with write tools behind a token.** As above; write tools get
  `Access::Token`. Move the token check in front of the call and map it to
  `Admission` (step 4); a read-only token on a write tool is `Admission::Forbidden`
  (ask `REGISTRY.target`). OAuth stays in the product; give its
  `resource_metadata` challenge in `TokenHelp::challenge` and
  `Admission::Unauthorized`. A route that answers a file (a zip export) stays a host
  route in front of `handle`, and its JSON form stays a tool.
- **A command line.** Use the same registry crate without a server: `REGISTRY.tool(name)`
  and `ToolDef::call(&backend, arguments)` run a tool, and `utcp_manual`,
  `mcp_tools` and `llms_txt` print the documents. A UTCP `cli` manual is not generated
  by this crate.

## Update a host from 0.5.0

The release is 0.6.0: `Paths` has a new field and `Interface` a new variant. The A2A
endpoint is on by default at `/a2a`, with the rules of `/mcp`; it cannot be turned off.
A host checks:

- **Router.** Send `/a2a` (`Paths::a2a`) to `Registry::handle`, as `/mcp`. The card now
  lists `/a2a` in `supportedInterfaces`: if the router answers it with its own 404, A2A
  clients fail. A host that refuses a large `Content-Length` before it reads the body
  does so for `/a2a` too.
- **A host route at `/a2a`.** `Registry::handle` now answers that path before the host
  does. Move the host route, or set another path: `Paths { a2a: "/agents/a2a",
  ..Paths::DEFAULT }`. `testkit::check` refuses a path of `Paths` that is used twice or
  that hides a tool route.
- **`Paths`.** With `Paths::DEFAULT` or `Paths { …, ..Paths::DEFAULT }` nothing changes.
  A struct literal that names every field must add `a2a`.
- **`allowed_origins`.** The list now lets these browser origins call `/a2a` too, with
  the same rules as `/mcp`. Keep only origins that may do there what they may do at
  `/mcp`.
- **Caller decisions.** A host that rate-limits, reads tokens or gives
  `Admission::Forbidden` for each request, or from `Registry::target`, needs no change:
  `target` names the tool of an A2A `SendMessage`. A host that decides only for some
  paths (the REST prefix and `/mcp`) must add `/a2a`.
- **Metrics by `Interface`.** A `match` on `Interface` must handle `Interface::A2a`; a
  store of `Interface::as_str()` gets the new value `a2a`. Sums of tool calls by
  interface add it.

## Call a tool over A2A

`/a2a` speaks A2A 1.0 over JSON-RPC 2.0 (`POST`, one request per body, no batches, no
streaming). A2A 1.0 has no field that names a skill, so a message names it in one data
part, as the `skill-call/v1` card extension says:

```json
{ "jsonrpc": "2.0", "id": 1, "method": "SendMessage", "params": { "message": {
  "messageId": "6f1d2c1e", "role": "ROLE_USER",
  "parts": [{ "data": { "skill": "get_book", "input": { "id": 42 } } }] } } }
```

- Send the header `A2A-Version: 1.0` (or the query parameter of that name). Only major
  and minor count; an absent value means 0.3, and every version except 1.0 is `-32009`.
  A second copy of the header or parameter is refused.
- Exactly one data part with `skill` and `input` (an object; absent means `{}`) and no
  other key, so that an argument in the wrong place is an error and not a call without
  it. Its `mediaType` is `application/json` or absent. Text parts beside it are context:
  **they are not read**. A `raw` or `url` part, or another media type, is `-32005`; two
  data parts are `-32602`; a `taskId` is `-32001`; a push notification configuration is
  `-32003`. Unknown fields of the message and the request are ignored.
- A data part is a protobuf `Value`, so protobuf clients (the SDK of the standard) send
  every number as a double. The input reads a double with no fraction below 2^53 as an
  integer (`2.0` is `2`); any other number stays as it is.
- The answer is a finished `Task`, never stored: `TASK_STATE_COMPLETED` with one artifact
  whose data part is the output of the tool, byte for byte the JSON of MCP and REST; or
  `TASK_STATE_FAILED` with a status message that has the text and the REST error object
  `{ "error": { "code", "message" } }`. Input that does not fit the tool is `-32602` with a
  `google.rpc.BadRequest` detail. A message with text only gets a `Message` with the
  skills and one complete example; the skill is never guessed. An unknown skill is
  `-32602` with the names.
- Identifiers are 128 random bits from the host (`getrandom`; `crypto.getRandomValues` on
  a Worker), made before the tool runs; a failing random source is `-32603` and runs
  nothing. A `contextId` of the client comes back unchanged. There is no timestamp.
- `GetTask` and `CancelTask` are `-32001`; `ListTasks` is an empty page, after a check of
  its filters (`status`, `historyLength`, `pageSize`, an empty `pageToken`: else `-32602`);
  `SendStreamingMessage`, `SubscribeToTask` and `GetExtendedAgentCard` are `-32004`; the
  four push notification methods are `-32003`. A2A errors carry a `google.rpc.ErrorInfo`.
- The rules of `/mcp` hold, with the same code: the origin rule and `allowed_origins`,
  64 KiB, the `Admission` (401 with `WWW-Authenticate`, 403, 429 with `Retry-After`), and
  a token tool runs only with `Admission::Allowed`. A JSON-RPC result or error is HTTP
  200; a notification (no `id`) runs nothing and gets 202 with no body, as at `/mcp`.
- A report for each `SendMessage` that names a skill (`interface: a2a`); none for other
  methods and for a text message. Input that does not fit the tool is `invalid_request`,
  as at REST and MCP (the JSON-RPC code is `-32602`).

## The A2A card

`supportedInterfaces` lists one interface: `JSONRPC`, version `1.0`, the URL of `/a2a`.
The card declares four optional extensions, identified by these URIs:
`https://github.com/adusingi/mobayilo-backend-kit/agent-surface/extensions/mcp/v1`
(`params.url`, `params.protocolVersions`), `…/utcp/v1` (`params.url`,
`params.utcpVersion`), `…/openapi/v1` (`params.url`) and `…/skill-call/v1`: how a message
calls a skill (the description) and `params.inputSchemas`, the input schema of each skill,
the same value as the MCP `inputSchema`. The example of each skill is its data part,
ready to send (`{"skill":"get_book","input":{"id":42}}`).

## Risks you accept

1. **The crate trusts the admission.** A host that gives `Allowed` without a check
   opens every token tool.
2. **Loopback origins may call `/mcp` from a browser.** A page on `http://localhost`
   of the user's machine can call the public server; it gets nothing that a direct
   request would not get, because the crate reads no cookie.
3. **Public tools have open CORS.** Any page may read their answers.
4. **The skill-call form is an extension of this repository.** A2A 1.0 has no agreed
   form to name a skill. A client that does not read the card extension and sends text
   only gets the clarification, never a call. When the standard agrees on a form, the
   crate can accept it beside this one: every other part is refused today.
5. **Schema limits are hints.** Agents see `minimum`, `maxLength` and so on; only the
   backend enforces them.
6. **No JSON-RPC batches.** Revision 2025-03-26 says that a server MUST support
   receiving batches; this server refuses them (400, `-32600`), because a batch would
   let one counted request run many tool calls past the rate limit and the `target`
   check. A 2025-03-26 client that sends a batch fails.
7. **The client name of a report is caller text.** Any MCP caller chooses it (see
   step 7): it is cleaned and cut, not checked against a list.
8. **No A2A task is kept.** A client that polls `GetTask` after a `SendMessage` gets
   `-32001`; the task in the answer is final.
9. **A2A reads integral doubles as integers.** A tool cannot tell `2.0` from `2` in an
   A2A input (REST and MCP read their JSON as it is).
10. **Discovery documents are built on each request**: 7–76 µs natively for the six
   test tools (see below). They grow with the tools: for 50 tools with 30 documented
   fields each, review 25 measured a card of 382,984 bytes (367,941 of them the
   `skill-call` input schemas) and an MCP `tools/list` of 388,385 bytes, at 1.5 ms per
   card natively (release). Each document answer has
   `cache-control: public, max-age=3600`, so the host can cache it at the edge (with the
   host in the cache key).

## Conformance

`examples/serve.rs` serves the test registry on `127.0.0.1`. Against it:

```sh
cargo run -p agent-surface --example serve -- 8794 &
uv run crates/agent-surface/conformance/check.py http://127.0.0.1:8794
(cd crates/agent-surface/conformance && npm ci && npm run mcp -- http://127.0.0.1:8794)
```

`check.py` validates the MCP answers of all four revisions against the official
`schema.json` of each revision (pinned commit), the agent card against the published
`a2a.json` and as the protobuf `AgentCard` of `a2a-sdk` 1.4.1, the UTCP manual as
`UtcpManual` of `utcp` 1.2.0 with real calls through `utcp-http` 1.1.15, and the OpenAPI
document with `openapi-spec-validator`. The A2A client of `a2a-sdk` 1.4.1, made from the
card URL only, finds `/a2a` in the card and sends: a success, a tool error, invalid
input, a text message, an unknown skill, a token skill without and with a token,
`GetTask`, and a wrong version; each result is checked against `a2a.json`.
`mcp_sdk.mjs` runs the official MCP TypeScript client 2.6.0 in the modes `auto`,
`legacy` and pinned 2026-07-28, with and without a token. Both are manual checks; CI
does not run them.

Result on 2026-12-23 (local): `check.py` prints `OK` — 27 MCP answers valid against the
schemas of the four revisions, a valid `AgentCard` (strict protobuf parse), 9 A2A
answers of the SDK client (4 results valid against `a2a.json`, every error as the
client expects), the UTCP calls and a valid OpenAPI document. `mcp_sdk.mjs` prints `OK`
for the five runs. The first run found that the SDK client sends numbers in a data part
as doubles (`99.0`); the A2A input now reads exact integer doubles as integers.

## Build, test, size

- `cargo test -p agent-surface` (the protocol tests of the source copies, the drift
  check and its mutation tests).
- `cargo clippy -p agent-surface --lib --target wasm32-unknown-unknown -- -D warnings`
- Measured 2026-12-23, local, rustc 1.99.1, release with LTO and one codegen unit, v0.5.0
  and this version in the same run. A `cdylib` with the six-tool test registry and one
  `handle` call, as Wasm (`wasm32-unknown-unknown`, no `wasm-opt`): v0.5.0 620,499 bytes
  (201,563 gzip); now 788,769 bytes (256,604 gzip). Of the 168,270 more bytes, the A2A
  endpoint with `getrandom` is 103,768 and the exact number parse (`float_roundtrip`)
  64,502.
- Native time per call, the same run (v0.5.0 in brackets): REST `get_item` 1.2 µs (1.0),
  MCP `tools/call` 1.9 µs (1.8), A2A `SendMessage` 7.7 µs; of these, about 3 µs are the
  four reads of the random source (system calls on macOS; `crypto.getRandomValues` on a
  Worker). Documents: MCP `tools/list` 61 µs, `/utcp` 76 µs, OpenAPI 58 µs, the card
  30 µs (16), `llms.txt` 7 µs. A measurement on a deployed Worker is still open.
- The agent card of the example server is 5,811 bytes (1,519 gzip); in v0.5.0 it was
  3,087 bytes.
