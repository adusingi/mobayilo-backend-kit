---
type: Guide
title: agent-surface
description: One tool registry, every agent interface — each tool is defined once, and REST dispatch, OpenAPI 3.1, MCP over stateless Streamable HTTP, a UTCP 1.0 manual, an A2A 1.0 agent card and llms.txt are generated from it.
tags: [rust, mcp, utcp, a2a, openapi, cloudflare-workers]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:21:53+09:00" }
---

# agent-surface

A product defines each tool once: a name, a title, a description for agents, a typed
input and output (serde and `schemars`), a REST binding, who may call it, what it does to
the world, tags, an example and a handler. Every agent interface is a pure function of
that list and of the origin of the request:

| View | Where (default path) |
| --- | --- |
| REST dispatch, `{ "success": true, "data": … }` envelope | `/api/v1/…` |
| OpenAPI 3.1 | `/api/v1/openapi.json` |
| MCP, stateless Streamable HTTP, revisions 2026-07-28, 2025-11-25, 2025-06-18, 2025-03-26 | `/mcp` |
| UTCP 1.0 manual (HTTP call templates on the REST routes) | `/utcp` |
| A2A 1.0 agent card (skills = tools) | `/.well-known/agent-card.json` |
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
(`ParamKind::IdOrSlug` fills `id` or `slug`).

## Use it in a Worker with D1

1. **Registry.** Define the tools and the `REGISTRY` static as above, in a crate without
   `worker` types, so that tests and a command line can use it too.
2. **Test.** Add `agent-surface = { …, features = ["testkit"] }` to `[dev-dependencies]`
   and one test: `agent_surface::testkit::check(&REGISTRY).unwrap();`. It checks unique
   names and routes, valid examples (the REST router maps each back to itself),
   self-contained schemas, and no drift between the views.
3. **Request.** In the `fetch` handler, refuse a `Content-Length` above
   `MAX_BODY_BYTES` (64 KiB) before you read the body. Build
   `Request { method: req.inner().method(), origin: url.origin().ascii_serialization(),
   path: url.path(), query: url.query().unwrap_or(""), headers, body }`. Pass the real
   method: `req.method()` of the `worker` crate turns an unknown method into `GET`.
4. **Caller.** Rate-limit the client first (for example a Workers rate limiting binding
   per IP) and give `Admission::RateLimited { retry_after_secs }` when it is over. Else
   read `Authorization: Bearer …`: no header is `Admission::Anonymous`; a token that is
   not valid is `Admission::Unauthorized { challenge }`; a valid token is
   `Admission::Allowed`. When a token may call only some tools, ask
   `REGISTRY.target(&request)` for the tool and give `Admission::Forbidden` for the
   others. Read no cookie here: the MCP endpoint answers any browser origin that it
   allows, so a cookie session would let pages act for the user.
5. **Backend.** Build the backend for this request over the `D1Database` binding, with
   what depends on the caller (limits, the owner of a token).
6. **Dispatch.** `let cx = Context { backend: &backend, admission: &admission,
   allowed_origins: &origins };` then `match REGISTRY.handle(&request, &cx).await`.
   `None`: the path is not part of the agent surface; answer it yourself (pages,
   sign-in, non-tool routes). `Some(answer)`: copy `answer.response` (status, headers,
   body) into a `worker::Response`.
7. **Metrics.** When `answer.report` is `Some`, write it (for example one Analytics
   Engine data point: `call`, `interface`, `outcome`, `client`) with `ctx.wait_until`,
   so that a failing binding never changes the answer.
8. **Origins.** `allowed_origins` are extra browser origins for `/mcp` (for example a
   hosted inspector), from a Worker variable. The own origin and loopback origins are
   always allowed.

## What the host must do itself

- Resolve the caller: token lookup, expiry, scopes, and the rate limit. The crate
  counts nothing and trusts the `Admission` that it gets.
- Refuse a large body before reading it; the crate refuses one above 64 KiB only after
  the host has read it.
- Pass the real method, the own origin and the raw query string.
- Check domain rules in the backend: `schemars` limits (`range`, `length`) are in the
  schemas but serde does not enforce them.
- Serve routes that are not tools (a file download, token introspection) before
  `Registry::handle`; they do not appear in the OpenAPI document.
- Run OAuth, if MCP clients must get tokens by themselves: the crate only sends the
  `WWW-Authenticate` challenge that `TokenHelp` or `Admission::Unauthorized` gives.
- Log nothing secret: the crate never sees a token, and a `Report` holds no argument.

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

## The A2A card extensions

The card lists no A2A interface (`supportedInterfaces: []`): the service does not speak
the A2A message protocol. It declares three optional extensions, identified by these
URIs: `https://github.com/adusingi/mobayilo-backend-kit/agent-surface/extensions/mcp/v1`
(`params.url`, `params.protocolVersions`), `…/utcp/v1` (`params.url`,
`params.utcpVersion`) and `…/openapi/v1` (`params.url`).

## Risks you accept

1. **The crate trusts the admission.** A host that gives `Allowed` without a check
   opens every token tool.
2. **Loopback origins may call `/mcp` from a browser.** A page on `http://localhost`
   of the user's machine can call the public server; it gets nothing that a direct
   request would not get, because the crate reads no cookie.
3. **Public tools have open CORS.** Any page may read their answers.
4. **A2A clients find no A2A interface.** Only the extensions point at MCP, UTCP and
   OpenAPI.
5. **Schema limits are hints.** Agents see `minimum`, `maxLength` and so on; only the
   backend enforces them.
6. **Discovery documents are built on each request** (about 50–65 µs natively for six
   tools, see below). Cache them at the edge if the tool count grows.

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
document with `openapi-spec-validator`. `mcp_sdk.mjs` runs the official MCP TypeScript
client 2.6.0 in the modes `auto`, `legacy` and pinned 2026-07-28, with and without a
token. Both are manual checks; CI does not run them.

## Build, test, size

- `cargo test -p agent-surface` (the protocol tests of the source copies, the drift
  check and its mutation tests).
- `cargo clippy -p agent-surface --lib --target wasm32-unknown-unknown -- -D warnings`
- Measured 2026-12-22, local, release with LTO: a `cdylib` with the six-tool test
  registry and one `handle` call is 597 KB raw, 195 KB gzip as Wasm (serde_json and
  schemars included). Native time per call: REST `get_item` 5.3 µs, MCP `tools/call`
  4.6 µs, MCP `tools/list` 64 µs, `/utcp` 57 µs, OpenAPI 46 µs. A measurement on a
  deployed Worker is still open.
