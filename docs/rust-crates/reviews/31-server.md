---
type: Review
title: "Review 31, server side: token permissions, worker-host, agent-activity"
description: Independent review of tickets 28, 29 and 30 and of the small changes of agent-surface before 0.7.0 — permissions on a token, the connections of a Worker, the record of what an agent did and the client request — with probes on SQLite and on the local Workers runtime, 14 guard mutations, and the answer if each file is part of its ticket.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T18:29:32+09:00" }
---

# Review 31, server side: token permissions, worker-host, agent-activity

Commit `304ad92` of `feat/cli-crates`, compared with `04f4d7e`. Scope:

- [ticket 29](../tickets/29-token-permissions.md): `crates/api-tokens`, `examples/api-tokens-sqlite`
- [ticket 28](../tickets/28-worker-host.md): `crates/worker-host`, `examples/agent-worker`, and the
  move of `examples/worker-starter`
- [ticket 30](../tickets/30-agent-activity.md): `crates/agent-activity`
- the changes of `crates/agent-surface` since `04f4d7e`

`cli-base` and `agent-cli` are out of scope; another reviewer has them. I wrote none of this code.

Method: I read the tickets, the diff and the files. Then I wrote short throwaway tests and one script
against `examples/agent-worker` on the local Workers runtime, and removed them. "Run" means that a
command gave the result. "Reasoning" means that I followed the code and did not run it.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --all-features` for the crates and examples of the scope, and `rate-limit` | Pass |
| `cargo clippy --all-targets --all-features -- -D warnings` for the scope | Pass |
| `cargo clippy` of `worker-host` on wasm32, with all features and with each of the 10 alone | Pass |
| `cargo fmt --check`, `cargo deny check` | Pass |
| `cargo audit` | Pass, with 4 allowed "unmaintained" warnings (N3) |
| `examples/agent-worker/scripts/e2e.py` | 102 checks pass |
| `examples/worker-starter/scripts/e2e.sh`, `browser.sh` | 293 and 241 checks pass |

No file under `examples/worker-starter/scripts` changed, as ticket 28 says.

## Verdict

**Release after the two Medium findings are corrected.** I found no way for a token to run a tool
without its permission over REST, MCP or A2A in the new program. No record is visible to another
person, and a stranger cannot write one. The Medium findings are an upgrade text that does not warn
about a return to the old program, and a client request that can name another record.

The same verdict for each crate, in the form that the website reads. The CTO session added this table from
the text above; the reviewer gave one verdict for the whole scope.

| Crate | Verdict | Medium findings |
| --- | --- | --- |
| `api-tokens` | **Release after fixes** | S1 |
| `agent-surface` | **Release after fixes** | S2 |
| `worker-host` | **Release after fixes** | None |
| `agent-activity` | **Release after fixes** | None |

| Severity | Number |
| --- | --- |
| Critical | 0 |
| High | 0 |
| Medium | 2 |
| Low | 9 |
| Note | 4 |

## Medium

### S1 — after a return to 0.6.0, a token that may only read can do everything

Place: `crates/api-tokens/README.md`, "Update a database of 0.6.0" (line 259), and
`crates/api-tokens/CHANGELOG.md`, "How to update from 0.6.0".

The text says that the old program works on the new table. That is true, and it is the problem: the
old program does not know the column. Its lookup selects `id, principal, digest, last_used_at`.

Proof (run): the 0.6.0 schema, then the migration, then an active token with the permission `read`.
The lookup of the tag `v0.6.0` returns its row. So the 0.6.0 host gives `Allowed` for every tool.

Effect: a product gives a read-only token to an agent that it trusts less, and later goes back to the
program of before, or runs both versions for a time in a gradual deployment. During that time the
token can write and publish, and nothing says so.

Correction: one step in both texts. Do not run 0.6.0 again after the first token with limited
permissions exists. If it is necessary, revoke the limited tokens first. In a gradual deployment,
create no limited token before the old version has no more traffic.

### S2 — `rest::client_request` can name another record than the input

Place: `crates/agent-surface/src/rest/client.rs:44` (`client_request`) and `:93` (`value_of`).

The comment says that the request is the opposite of `build_input`. For a path parameter of the kind
`IdOrSlug` it is not.

Proof (run), input of the client, path, and what the router of the server reads:

```text
get_item {"slug":"42"}          -> /api/v1/items/42   -> {"id":42}
get_item {"slug":"007"}         -> /api/v1/items/007  -> {"id":7}
get_item {"id":7,"slug":"saw"}  -> /api/v1/items/7    -> {"id":7}
list_items {"limti":5}          -> /api/v1/items      -> {}
```

In the first two, a slug of digits becomes an id. In the third, the slug goes away, although the two
can name different records. In the fourth, a field that the tool does not have goes away; the server
would refuse it, but never sees it.

Effect: a program that calls a change or a delete by slug can act on the record with that number. It
gets a good answer. I did not find this in a command of `agent-cli`, because there a person types one
value and not a field name. The function is public, and its comment promises more.

Correction: give `invalid_request` when the value would not come back as the same field (a slug that is
all digits), when both `id` and `slug` have a value, and when a query tool has a field that is no
parameter. Simplest: build the input again with `build_input`, compare it without the `null` fields,
and refuse a difference. Add these four inputs to `tests/client_request.rs`.

## Low

### S3 — a caller over the limit still costs its body

Place: `crates/worker-host/README.md:151` ("so that a caller over the limit costs no body"), and the
handler in the same README, `examples/agent-worker/src/lib.rs`, step 2.

The handler calls `surface::request` for every caller, also after `RateLimited` and `Unauthorized`.

Proof (run): a request that sends 100 bytes of a body of 60,000 and then waits. A caller over its
limit, and one with a malformed token, get no answer in 4 seconds. The 429 and the 401 come only after
the whole body.

Effect: refused callers hold requests open and use up to 64 KiB each. The README says that they cannot.

Correction: read the body only for `Anonymous` and `Allowed`, and give `handle` a request without a body
for the others. Or correct the sentence. The first one needs care: an A2A or MCP 401 takes the `id` of
the message from the body.

### S4 — three README lines do not compile in a handler

Place: `crates/worker-host/README.md`, "Use it", steps 3 and 4; `crates/agent-activity/README.md`, step
5.

Proof (run): `d1::run(&db, &sql::prune(…)?).await?` and the same with `sql::revoke`, in a function that
returns `worker::Result`, give `E0277: ? couldn't convert the error to worker::Error`. No test
compiles these blocks; the tests cover only the large ones. Step 4 (`transport.prepare(&message)?`) has
the same form; I did not compile it.

Correction: write `.map_err(|e| e.to_string())?`, as `mail-delivery` does, and mark these blocks in the
example, so that a test compares them.

### S5 — the interface of a record is what the client says

Place: `crates/agent-surface/src/rest/mod.rs:99`, and `crates/agent-activity/README.md`, "What it
guarantees" and "Risks you accept".

Proof (run): the same REST call with `X-Agent-Surface: cli`, `utcp` and `phone` makes records with
`cli`, `utcp` and `rest`.

Effect: the owner reads "cli" and thinks of the command line, but every holder of the token can write
this header. Only three fixed words are possible, so no text of the caller is stored. `mcp` and `a2a`
cannot be written this way.

Correction: one line in "Risks you accept": `rest`, `utcp` and `cli` are the word of the client.

### S6 — a call that is too large makes a record over REST only

Place: `crates/agent-surface/src/mcp/mod.rs` and `src/a2a/mod.rs` (`post` returns no report for a large
body), against the table "Which calls to keep" of `agent-activity`.

Proof (run): one `save_note` of 70,000 bytes with a good token, in three ways. All three get a 413. One
record exists: `rest`, `payload_too_large`.

Effect: the owner sees some failed calls and not others. Nothing ran, so no change is hidden.

Correction: say it in "Risks you accept". The body is not read, so its tool is not known. No code.

### S7 — the order with one batch loses the calls that were refused or failed

Place: `crates/agent-activity/README.md`, "No change without a record", second point.

The text says: write `ok` in the batch and do not call `keep` for the same call again. A batch that
fails stores nothing. A call without the permission never reaches the tool, so no batch exists. A
product that turns `keep` off for this tool has no record of either one, but the table in the same README
says to keep both. Evidence: reasoning, with the e2e check "a failed change leaves no record".

Correction: with the batch, call `keep` when the outcome is not `ok`.

### S8 — no test for a body whose first part ends exactly at the limit

Place: `crates/worker-host/src/body.rs:14`, `crates/worker-host/src/tests/body.rs`.

Proof (run): with `<` in the place of `<=`, every native test passes. With this change, a body of 10
and then 5 bytes at a limit of 10 gives 10 bytes, so a cut body looks like a whole one. The code is
correct today.

Correction: one more case: `run(&[10, 5], 10)` gives `(11, 2)`.

### S9 — an origin with the default port is accepted, and then refuses its own pages

Place: `crates/worker-host/src/surface.rs:18` (`Origin::new`).

Proof (run): `https://example.com:443` is a good `Origin`. A browser page of this site sends
`https://example.com`, and `/mcp` answers 403. `https://..`, `https://-` and the port 0 are accepted too.

Effect: it fails closed, but the cause is hard to find. The type exists to find such a mistake early.

Correction: refuse `:443` with `https`, `:80` with `http`, and the port 0.

### S10 — a token name can be cut, although the README says never

Place: `crates/agent-activity/src/check.rs:37` (`kept`), README line 27, and the comment of
`MAX_NAME_BYTES`.

Proof (run): a name of 50 characters U+061C has 100 bytes, so `api-tokens` accepts it. Each one becomes
`�`, which has 3 bytes in the place of 2. The stored name has 33 characters and ends with `…`.

Effect: small; such a name is rare. The sentence is wrong.

Correction: "a name from `api-tokens` is not cut, except when characters in it are replaced".

### S11 — the permission step of the example Worker has no test against an open default

Place: `examples/agent-worker/src/access.rs:9` (`permission_of`).

Proof (run): with `_ => Some("write")` in the place of `_ => None`, every test of `agent-worker` passes.
The same code in `tests/readme_host` of `agent-surface` has the test
(`a_tool_with_no_answer_is_refused_for_every_token`). The README of `worker-host` sends the reader to
this copy, and no test compares it with the README of `api-tokens`.

Effect: a later change can open new tools in the copy that products take.

Correction: see "Simpler" below. With one shared function, one test is enough.

## Note

- **N1.** Without `ORDER BY at` in `PRUNE_ACTIVITY` all tests pass, because the index gives the same
  order. So "a test fails for each of the 46" of ticket 30 is not true for this one. Keep the clause:
  it says what is meant.
- **N2.** A level with `OnFailure::Allow` that cannot count sets `Bindings::failed`. If a later level is
  really over its limit, the handler answers 503 and not 429 with `Retry-After`. Reasoning only. The
  README uses `Refuse` for all levels, so its example is correct.
- **N3.** `worker` 0.9 brings `chrono`, which `cargo audit` names as unmaintained. It is no
  vulnerability. The other three warnings do not come from a crate of this scope.
- **N4.** A token without the permission and with an MCP version that does not exist gets a 400 that also
  has `insufficient_scope` in `WWW-Authenticate`. The tool does not run.

## Is each file part of its ticket?

Not part of tickets 28, 29, 30, or of the client request of ticket 27:

- `AGENTS.md`, `.github/workflows/ikarita.yml`, `docs/ikarita/.gitignore`, and the pages under
  `docs/ikarita/` of parts that did not change (`js-app/`, `outside-service/`, `stripe-protocol`). They
  come from a new version of the map tool. The first two are in `7ce6c56`, whose subject is
  `agent-surface`. They do no harm; a commit of their own is better.

Near the edge, and I would keep them:

- `site/catalogue.py`: tickets 28 and 30 leave the page of the site to the release. The change only lists
  the crates as "in progress".
- `ActiveToken::name` in `api-tokens`: ticket 30 needs it and says so.
- `prune_principal`: ticket 30 asks for a prune by age. An account that closes needs this one.

All other changed files of the scope belong to their ticket.

### Simpler

- The step "permission of the tool, else `Forbidden` with its header" exists in the README of
  `api-tokens`, in `tests/readme_host/permissions.rs` and in `examples/agent-worker/src/access.rs`, and
  each product will copy it. This is the cause that ticket 28 gives for `worker-host`. A function there
  that takes the registry, the request, the `Caller` and `permission_of` can replace the product copies.
  Only `permission_of` stays in the product. This also closes S11.
- `caller` exists in `worker-host`, in the README of `agent-surface` (step 4) and in the README of
  `rate-limit` (step 4). The last two are for other hosts. One of them can point to the other.
- I found no public function in the three crates that has no use or no reason.

## What I tried that held

- **A token with `read` only, against `save_note`** (run): MCP with no version header, with `2025-03-26`,
  `2025-06-18` and `2025-11-25`, an unknown version, a batch, a notification, a repeated `name` key,
  REST with a `..` in the path and with a `/` at the end, and A2A. Nothing was saved. `target` and
  the dispatcher parse a message with the same function.
- **Two different tokens in one request** (run): 401.
- **Damaged permission text**: a wrong order, two spaces, a tab, a comma and capitals give no permission.
  The guard has a test that fails without it.
- **The migration**: on SQLite, and on the local D1 with a table of 0.6.0 (run). The row stays and has no
  permission. A second run fails with "duplicate column" and changes nothing.
- **A change of permissions and a revoke**: by id, app and principal, on an active token. A call that
  found its token before the change ends with the old answer; the README says it.
- **Records**: no token, a bad, a revoked or a malformed one makes none. Lists need the app and the
  principal, and a cursor or a token id of another person gives nothing.
- **Pages and plans**: 20 rows read for a page of 20 on the local D1 with 5,000 more rows, and the plans
  with 200,000 rows on SQLite.
- **D1 values**: 2^53 - 1, `NULL`, text with an emoji, bytes, an integer that is too large, and a batch
  whose second statement fails.
- **The log** of the whole e2e run has no address, token, principal or table name.
- **Direction**: no logic crate depends on `worker` or on `worker-host`.
- **Mutations**: 14 guards changed one at a time. 10 made a test fail. 3 passed all tests (S8, S11, N1).
  One did not compile, so it proves nothing.

## What I did not check

- A deployed Worker, a real D1, CPU time, the real limits of the bindings, and replicas of D1.
- A rate-limit binding that throws, and a D1 result without a number of changed rows. The local runtime
  cannot make them, as ticket 28 says.
- A lost reply of D1. I read the texts about it, and did not cause one.
- The Wasm sizes of ticket 28, and the numbers 31, 22 and 46 of the authors' own mutations.
- The official MCP and A2A client programs against the new Worker.
- Compressed request bodies, and a body that stops in the middle.
- An independent check of this review. No other agent has read it.
