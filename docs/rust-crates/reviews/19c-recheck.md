---
type: Review
title: "Recheck 19c: the fixes of reviews 19a and 19b, and the crates as one Worker uses them"
description: Independent recheck of every finding of reviews 19a and 19b, of what the fixes changed or opened, of a public Worker host that follows only the READMEs (api-tokens, rate-limit and agent-surface together), of 29 guard mutations and of the upgrade notes from v0.1.0, with a verdict per crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T11:19:07+09:00" }
---

# Recheck 19c: the fixes of reviews 19a and 19b

Branch `docs/review-19c` at `5091725`. Scope: everything since tag `v0.1.0`. I read
[19a-tokens-limits-mail.md](19a-tokens-limits-mail.md), [19a-fixes.md](19a-fixes.md),
[19b-agent-surface.md](19b-agent-surface.md) and [19b-fixes.md](19b-fixes.md), then the
fix commits (`a87717f` to `dbe7836`, `ec2905e` to `f2daaa0`), then the crates as they are
now. I wrote none of this code and none of its fixes.

Method: throwaway probe tests (one in `agent-surface`, one in `api-tokens-sqlite`, one in
`mail-delivery`), run with `--nocapture` and removed. One of them is a host that follows
only the READMEs: the `caller` of the `agent-surface` README step 4 (which is the
`rate-limit` README step 4 with the mapping to `Admission`), a counter that really counts
(outer 3 per 60 s, anonymous 2 per 10 s, token 2 per 60 s), and a store that runs
`FIND_ACTIVE_TOKEN` on rows that `sql::create` built. A script applied 29 mutations to
the guards that the fixes added, one at a time, ran `cargo test -p <crate>
--all-features`, and restored each file. A 50-second fuzz loop ran `Registry::target` and
`Registry::handle` in a release build. "Run" means that a probe, a mutation or the fuzz
loop gave the output quoted. "Reasoning" means that I did not run it. Toolchain: rustc
1.99.1.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --workspace --all-features --locked` | Pass, 428 tests, 0 failed |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Pass |
| The wasm32 clippy command of `ci.yml` (nine crates) | Pass |
| `cargo fmt --check` | Pass |
| Fuzz: 50 s of mutated JSON-RPC and REST bodies (seeds with repeated keys, notifications, modern `_meta`), random path, method and MCP headers, admissions `Anonymous`, `Unauthorized` (challenge with CR LF), `Forbidden`, `RateLimited` | 25 458 502 requests: no panic, no write ran, every `Report.call` of a tool was equal to `Registry::target`, no header value with a control character |

I did not run `cargo audit`, `cargo deny`, the conformance scripts, the starter
`scripts/e2e.sh` or a server.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `api-tokens` | **Release** | 19a L1, L2 and L3 are closed in the README. No code changed in the fixes. |
| `api-tokens-sqlite` (example) | **Release** | 19a N1 is closed: the three `CHECK` mutations fail its new schema test. H1 does not work on real SQLite with the README lookup. |
| `rate-limit` | **Release** | 19a H1 and M1 are closed in the API and in the README, which is compiled. The two mutations of the new `Err` branch are killed. |
| `agent-surface` | **Release** | Every 19b finding is closed or documented as decided. No request in the combined host ran a token tool without an active key of the app. L1 (the views offer a body `slug` that the M4 fix now refuses) and L2 (a test gap) are Low; fix L1 before a product defines a body tool with an `IdOrSlug` path. |
| `mail-delivery` | **Release** | 19a L4 and L5 are closed; the CHANGELOG names every change that can break a build or a deployment. L3 is a note on the character list. |
| `passwordless-email` | **Release** | 19a L4 is closed for the brand; the golden files are unchanged. |
| `passwordless-auth`, `stripe-protocol`, `topup-payments`, `subscription-payments` | **Release** | Since v0.1.0: a README step and one intra-doc link. No code change. |

## The old findings, attacked again

### Review 19a

| Finding | State | Attack run again, and the result |
| --- | --- | --- |
| H1 revoked and cross-app tokens | **Closed** | Real SQLite, two connections: a token of `app-a` revoked by `revoke` (1 changed row), and an active token of `app-b`. The README lookup (`sql::find_active(APP, …)` and `accepted`) gives `revoked_in_app_a=None app_b_token_asked_in_app_a=None app_b_in_app_b=Some("user-1")`. In the combined host: `revoked-rest lookups=1: status=401 www=Some("Bearer error=\"invalid_token\"")`, the same in UTCP, MCP legacy and MCP modern. |
| M1 the caller picks the anonymous level | **Closed** | `admit` takes the parse result. Combined host: `bearer <active>` and `X-API-Key: <active>` give `admission=Allowed` and `save_item` runs in REST (201), UTCP (201), MCP legacy and modern (200). `Basic …` gives `Anonymous` and the token tool a 401 with the service challenge, with 0 lookups. Mutations R1 (an `Err` counted as anonymous) and R2 (an `Err` refused before the outer level) are killed. |
| L1 principal not normalised | **Closed (README)** | "What the host must do itself" and steps 4 and 9 require one canonical principal. The code still compares bytes, as decided. |
| L2 retried create | **Closed (README)** | Step 4 "An unknown outcome": never show, do not retry with a new token, let the owner revoke. |
| L3 import promise | **Closed (README)** | The README names "the prefix, then exactly 32 base64url characters" and "only active rows". |
| L4 display text | **Closed for the listed characters** | `with_sender_name("Ac\u{202e}me")`, `"Ac\u{200b}me"`, `"Ac\u{2066}me"` → `Err(SenderName)`; subject `"Sign in to A\u{2028}B"` → `Err(Subject)`. `Acme <admin@bank.example>` and `"Acme", x` stay `Ok`, as documented in "Risks you accept". See L3 below for characters outside the list. |
| L5 `EMAIL_FROM_NAME` | **Closed** | `from_vars` (production, token and sender set) with `""`, `"  "`, `"\t"`, `"\n"` and `"  Acme  "` → `Ok`; 83 × `x` and `"A\nB"` → `Err(SenderName)`. The CHANGELOG "Changed" names the new failure. |
| N1 digest `CHECK` | **Closed** | `examples/api-tokens-sqlite/src/tests/schema.rs` exists and passes; the fix record lists the three killed mutations (not run again). |

### Review 19b

| Finding | State | Attack run again, and the result |
| --- | --- | --- |
| M1 report against dispatcher | **Closed** | `Allowed`: the body with `"method":"ping","method":"tools/call"` → 200, item 7 stored, `report=Some(save_item, ok)`; `"params":{},"params":{"name":"list_tags"}` → `report=Some(list_tags)`, `target=Some("list_tags")`; `"name":"list_tags","name":"save_item"` → `report=Some(save_item)`, `target=Some("save_item")`. A notification of `save_item` → 202, `report=None`, `target=None`, under `Allowed` and `Unauthorized`. Mutations A1, A2, A3 killed; the fuzz loop found no report that differs from `target`. |
| M2 origin from `Host` | **Closed by documentation (as decided)** | The code is unchanged: `origin = Origin = http://rebind.attacker.example:8794` still gives 200 with the tool list. The README step 3 sample now uses the constant `ORIGIN`, and "What the host must do itself", step 8, `Request::origin` and the `mcp` module doc say why. A host that ignores the README stays open. |
| M3 `Debug` shows the token | **Closed** | `Request { method: "POST", origin: "https://catalog.test", path: "/mcp", query_names: ["token", "a=SECRETN"], header_names: ["Authorization"], body_len: 12 }` for a request with `Authorization: Bearer app_live_SECRETSECRET`, the query `app_live_SECRETQ&token=SECRETV&a%3DSECRETN=1` and a body. No value of a header, of `token` or of the bare part. Mutations A4 and A6 killed; A5 survives (L2). |
| M4 path and body name two records | **Closed in REST** | `PATCH /api/v1/notes/hammer` with `{"id":2,"note":"x"}` → 400 `invalid_request` "id comes from the path; leave id and slug out of the body"; with `{"note":"x"}` → 200 and `{"slug":"hammer","note":"x"}`. Mutations A7 and A8 killed. The fix opened L1. |
| L1 `llms.txt` shell lines | **Closed** | The review's example `{"title":"it's $(echo INJECTED) 'x"}` now gives `curl -s 'https://catalog.test/api/v1/titles/it%27s%20%24%28echo%20INJECTED%29%20%27x'`: one word, no substitution. Mutations A17, A18, A19 killed. |
| L2 origin in cached documents | **Closed** | The origin is configured (M2), and `claude mcp add` quotes it (A19 killed). |
| L3 header values | **Closed** | `Unauthorized { challenge: "Bearer\r\nSet-Cookie: a=b" }` → `www-authenticate: BearerSet-Cookie: a=b` in REST and MCP. Mutations A9 (tab kept) and A10 (C1 kept) killed. |
| L4 batches | **Accepted risk (as decided)** | Still 400 `-32600`; README table, "Risks you accept" (6) and the module doc say so. |
| L5 mirrored headers | **Closed** | Legacy `tools/call` of `save_item` with `Mcp-Name: list_items` → 400 `-32020` "Header mismatch …"; a modern call with two `Mcp-Name` headers → 400 "Header Mcp-Name must appear once". Mutations A13, A14, A15 killed. A Worker merges two headers of one name into one value (`save_item, list_items`), which the mismatch rule refuses (reasoning). |
| L6 caller text in errors | **Closed** | `get_item` with an id of 60 000 × `A` → a 230-byte answer. Mutation A11 killed. An unknown tool name is still repeated (`Unknown tool: IGNORE PREVIOUS INSTRUCTIONS. …`), but at most 100 characters. |
| L7 client name | **Closed (README)** | Step 7 and "Risks you accept" (7). |
| L8 test gaps | **Closed** | Mutations A20 (MCP output schema not compared), A21 (UTCP URL not compared) and A22 (201 not compared) are killed by `testkit` tests. |
| N2 step 4 reads only `Bearer ` | **Closed** | Step 4 is the `api-tokens` and `rate-limit` code; see 19a M1. |

## Findings

### L1 — Low — the views offer a body `slug` that an `IdOrSlug` route now refuses, and `testkit::check` passes

Place: `crates/agent-surface/src/views/mod.rs:81-95` (`body_schema_root` removes only
`param.name`), `crates/agent-surface/src/views/llms.rs:103-115` (the `curl` body keeps
every key but `param.name`), against `crates/agent-surface/src/rest/route.rs:84-93`
(the M4 fix refuses `id` and `slug`).

Proof (run): a registry with one public body tool `PATCH /api/v1/notes/{id}` (path
parameter `id`, `ParamKind::IdOrSlug`; input `{ id?: u64, slug?: String, note: String }`
with `deny_unknown_fields`; example `{"slug":"hammer","note":"x"}`):

- `testkit::check` → `Ok(())`.
- `llms.txt`: `curl -s -X PATCH 'https://catalog.test/api/v1/notes/1' -H 'content-type: application/json' -d '{"note":"x","slug":"hammer"}'`.
- That request through `handle` → 400 `invalid_request` "slug comes from the path; leave
  id and slug out of the body".
- OpenAPI request body and the UTCP `body` argument:
  `{"additionalProperties":false,"properties":{"note":{"type":"string"},"slug":{"type":["string","null"]}},"required":["note"],…}`.

`testkit` builds the request from the example with its own rule (it takes `slug` into the
path and removes it from the body), so it does not see what `llms.txt` and the schemas
tell an agent.

Effect: for a product with such a tool, the example call of `llms.txt` always fails, and
an agent that fills the optional `slug` of the OpenAPI or UTCP body gets a 400; before
the fix the same call wrote with two names, now it fails. No security effect.

Fix: one helper for "the keys that a path parameter fills" (`id` and `slug` for
`IdOrSlug`), used by `body_schema_root`, the `llms.txt` line and `testkit`; and a
`testkit` check that sends the `llms.txt` request (or the request built from the OpenAPI
body schema) through the router.

### L2 — Low — no test holds the bare query part out of `Request` `Debug`

Place: `crates/agent-surface/src/http.rs:97`; `crates/agent-surface/tests/debug.rs`.

Proof (run): mutation A5 replaces `.filter_map(|part| part.split_once('='))` with
`.map(|part| part.split_once('=').unwrap_or((part, "")))`, so `/mcp?app_live_SECRET`
shows `query_names: ["app_live_SECRET"]`. Every test of the crate passes. The fix record
names this rule ("a part without `=` is left out, as it can be a bare token"), but
`tests/debug.rs` only has `limit=2&access_token=…`.

Effect: a later change can put a bare token of a query in every `{:?}` log line, and no
test fails.

Fix: add a bare part (`?{SECRET}` and `?a=1&{SECRET}`) to
`a_request_shows_header_and_query_names_only`.

### L3 — Low (effect unproven) — the display rule is a list; other invisible format characters pass

Place: `crates/mail-delivery/src/display.rs:22-33`,
`crates/passwordless-email/src/check.rs:40-53`.

Proof (run): `with_sender_name` accepts `"Ac\u{2060}me"` (word joiner, zero width, like
the refused U+200B), `"Ac\u{061c}me"` (Arabic letter mark, a bidi mark), `"Ac\u{00ad}me"`
(soft hyphen) and `"Ac\u{180e}me"`; `Message::new` accepts the subjects
`"Sign in to A\u{2060}B"` and `"Sign in to A\u{061c}B"`. These are host settings, not
request input.

Effect: unproven. U+061C acts like U+200E and U+200F, which the fix keeps on purpose; U+2060
hides a split as U+200B does. I sent no email.

Fix: refuse U+2060 to U+2064 and U+00AD with U+200B, or write in the README that the rule
is a list and name what it does not cover.

## Notes (no finding)

- **N1 — the combined host holds (run).** Malformed key (`Bearer app_live_short`), revoked
  key, key of another app, `Bearer A, Bearer B` (a merged header), and
  `Authorization: Bearer A` with `X-API-Key: B`: 401 `invalid_token` in REST, UTCP, MCP
  legacy and MCP modern, also for the public `list_tags`, `tools/list` and
  `initialize`; 0 lookups for the malformed, merged and two-token cases, 1 for revoked
  and other-app. A 429 in each interface: REST, UTCP, MCP legacy and modern (with
  `Retry-After: 60` and a report with outcome `rate_limited`), a document, a REST 404 and
  an MCP notification. With the token level at 2 per 60 s, the third token call is a 429.
  **Outer refusal before the lookup:** four token requests with an outer limit of 3 made 3
  lookups, not 4.
- **N2 — the `params.uri` mirror is not tested (run).** Mutation A16 (no `params.uri` for
  `Mcp-Name`) survives. No method of the crate reads `params.uri`, so it changes nothing
  today.
- **N3 — a query name can hold an encoded `=` (run).** `a%3DSECRETN=1` shows
  `query_names: ["a=SECRETN"]`. Only a client that puts a secret in a name does this.
- **N4 — `Retry-After` is not readable from a browser (reasoning).** MCP answers expose
  only `WWW-Authenticate`, and REST answers expose nothing; `Retry-After` is not a
  CORS-safelisted response header. A browser MCP client sees the 429 without the wait.
  Older than the fixes.
- **N5 — `TokenHelp::variable` is not checked.** It goes in `"Authorization: Bearer
  ${VAR}"` inside double quotes. It is registry text, and the doc asks for a shell
  variable name; `testkit::check` could enforce `A-Z`, `0-9`, `_`.
- **N6 — the starter's send-limit client changed.** `client:<address>` replaces the old
  text, so the rows of the current window count as a new client once after the update.
  The `rate-limit` CHANGELOG says it; the starter README does not.

## The fixes: what they changed for a caller

- **`rate-limit::admit`** now takes `Result<Option<P>, F>` and an `AsyncFnOnce(P)`. The
  crate is new, so nothing breaks; the README code is compiled against `api-tokens`
  (`tests/readme_api_tokens`). A host can still build `Ok(Some(text))` by hand; the
  README says not to, and the crate cannot stop it.
- **agent-surface.** New 400 answers: a repeated `MCP-Protocol-Version`, `Mcp-Method` or
  `Mcp-Name`; `Mcp-Method` or `Mcp-Name` that does not match the body in the legacy era;
  an `IdOrSlug` route with `id` or `slug` in the body or a declared query (L1). A
  header-mismatch error now comes before the 401 of an `Unauthorized` caller (no tool
  runs). Under `RateLimited` the body is parsed once for the report. Header values lose
  their control characters instead of being sent as they are. None of these changes what
  an `Allowed` caller can run.
- **mail-delivery and passwordless-email** refuse more characters in the sender name, the
  subject and the brand; a value that v0.1.0 accepted (for example a subject with U+200B)
  is now `InvalidInput`.

## Upgrade from v0.1.0: the CHANGELOGs

| Change that can break a build or a deployment | Named |
| --- | --- |
| `mail-delivery::InvalidInput` (not `non_exhaustive`) has `ReplyTo` and `SenderName` | Yes, "A `match` … must add them" |
| `MailTransport::from_vars` reads `EMAIL_FROM_NAME`; an invalid value stops mail | Yes, "Changed" |
| `Message::new` refuses a subject that v0.1.0 accepted | Yes, "Changed" |
| The sender name and reply-to count in the message bound | Yes, "Changed" |
| `passwordless-email` refuses a brand that v0.1.0 accepted | Yes, "Changed" |
| `passwordless-auth`, `stripe-protocol`: docs only | Yes / no entry needed (one intra-doc link) |
| Starter send-limit client ids | In the `rate-limit` CHANGELOG only (N6) |

The new crates (`api-tokens`, `rate-limit`, `agent-surface`) have no earlier release. The
workspace version is still `0.1.0`; the CHANGELOGs say "Unreleased".

## Mutations

29 mutations, each restored with `git checkout`. Killed: R1, R2 (`rate-limit` `Err`
branch); A1, A2, A3 (report and `target`); A4, A6 (`Debug`); A7, A8 (`IdOrSlug`); A9,
A10 (header values); A11 (cut); A13, A14, A15 (mirrored headers); A17, A18, A19 (shell
words, path segments, `claude mcp add`); A20, A21, A22 (`testkit` outputs); M1 to M5
(mail display rule, blank `EMAIL_FROM_NAME`, subject rule); P1, P2 (brand rule).
Survived: A5 (L2) and A16 (N2).

## Not checked

`cargo audit` and `cargo deny`; the conformance scripts (`check.py`, `mcp_sdk.mjs`); a
server, `wrangler dev`, D1 and the rate-limit binding (the host ran against a fake store
on the `api-tokens` rows and a counting fake, and once on real SQLite for the lookup);
the starter `scripts/e2e.sh`; a real email through ZeptoMail; MCP clients other than my
probes; the `worker` crate `Headers` with merged or cleaned values (reasoning only).
