---
type: Review
title: "Fixes of recheck 19c, and the preparation of release 0.2.0"
description: What was changed for each finding of recheck 19c (L1, L2, L3, N2, N5, N6) in agent-surface, mail-delivery, passwordless-email and the starter, with the tests that fail without each change; then the version 0.2.0, the CHANGELOGs, the install tag and the upgrade notes; and the gates, the starter e2e script and the conformance scripts that were run.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T11:35:04+09:00" }
---

# Fixes of recheck 19c

Recheck: [19c-recheck.md](19c-recheck.md). Ticket:
[19-review-v0-2-0.md](../tickets/19-review-v0-2-0.md). Each test below failed before
its change. "Mutation" means: change the code by hand, run `cargo test -p <crate>
--all-features`, restore the file. Toolchain: rustc 1.99.1.

## L1 — one rule for the fields that a path parameter fills

- `Param::keys` (crate-internal, `binding.rs`): `id` and `slug` for `IdOrSlug`, else the
  name. It is used by the router (`rest/route.rs`, the 400 of review 19b M4), the
  body schema of OpenAPI and UTCP (`views::body_schema_root`: the keys leave
  `properties` and `required`), the `llms.txt` line and the drift checks of `testkit`.
- `rest/example.rs` `example_request`: the path, query and body that carry an example
  input. A path parameter takes the first of its keys that the example holds (else its
  own example value); the body loses every key of every path parameter. `llms.txt`
  writes its `curl` line from it.
- `testkit::check` no longer builds the request with its own rule. The new
  `testkit/llms.rs` reads the `curl` line of each tool in `llms.txt` as the shell reads
  it (single and double quotes, backslash, no expansion; an operator or an open quote
  is a problem), sends method, path, query and body through `route` and `build_input`,
  and compares the result with the example input.
- The review's tool (`PATCH /api/v1/notes/{id}`, example `{"slug":"hammer","note":"x"}`)
  now gives `curl -s -X PATCH '…/api/v1/notes/hammer' -H 'content-type:
  application/json' -d '{"note":"x"}'`, and that request gives 200 with the example.
- Tests: `tests/id_or_slug_views.rs` (the `llms.txt` line and its answer; the OpenAPI
  and UTCP body of that tool and of a tool with a required `slug` have only the other
  field, in `properties` and in `required`); `testkit::tests`
  `an_llms_request_that_the_router_refuses_fails` (an `id` that differs from the
  example, a `slug` in the body, a path that reaches no tool, a `;` in the line, a URL
  on another origin) and `shell_words_reads_quotes_and_refuses_operators`.
- Mutations, each killed: the body schema removes only `param.name`; the example body
  removes only `param.name`; `testkit::check` skips the `llms.txt` check.
- README "Rules that the views rely on" and the `testkit` list say it; CHANGELOG
  "Fixed (review 19c)".

## L2 — a bare query part in `Debug`

- Test only: `tests/debug.rs` `a_request_shows_header_and_query_names_only` now has
  `?{SECRET}&limit=2&access_token={SECRET}&a=1&{SECRET}`. Mutation A5 of the review
  (keep a part without `=`) fails it.

## L3 — the display rule

- `mail-delivery/src/display.rs` and `passwordless-email/src/check.rs` also refuse
  U+00AD, U+061C, U+180E and U+2060 to U+2064 (all general category `Cf`, checked with
  Python `unicodedata` 17.0.0). U+200C to U+200F stay.
- The READMEs, the docs of `InvalidInput::SenderName` and `Branding::name` and both
  CHANGELOGs name the new characters and say that the rule is a list, not a look-alike
  check.
- Tests: `mail-delivery/tests/display_text.rs` (`REFUSED`, sender name and subject)
  and `passwordless-email` `a_brand_with_bidi_zero_width_or_separator_characters_is_refused`.
  The golden files are unchanged.

## N2 — the `params.uri` mirror

- Test only: `tests/mcp_headers.rs` `mcp_name_mirrors_params_uri`: a legacy
  `resources/read` with `Mcp-Name` equal to `params.uri` is not a header mismatch, and
  with another value it is. Mutation A16 (no `params.uri`) fails it.

## N5 — the token variable

- `testkit::check` refuses a `TokenHelp::variable` that is not a POSIX shell name
  (ASCII letters, digits and `_`, not a digit first) when a tool needs a token. A
  registry without token tools does not use the variable and is not checked. The doc
  of `TokenHelp::variable` says so.
- Tests: `tests/token_variable.rs` (good and bad names, among them an empty one and
  `T}"; id; "`; a registry without token tools). Mutation (no check) is killed. The
  injection case is also caught by the `llms.txt` check of L1.

## N6 — the starter README

- One sentence in the first list item: the client key is `client:<address>` since
  0.2.0, so after an update from 0.1.0 the send limit of each client starts again from
  zero once. The key in 0.1.0 was the bare address (`git grep` of `v0.1.0`).

## Release preparation for 0.2.0

- Workspace version and starter version `0.2.0`; `Cargo.lock` and
  `examples/worker-starter/Cargo.lock` changed only in the version lines of the
  workspace packages.
- Every CHANGELOG has `## 0.2.0 — 2026-12-22`. `passwordless-auth` and
  `stripe-protocol` say "No code change" (a README step and one intra-doc link);
  `topup-payments` and `subscription-payments` say "No change".
- Root README: the install example names `v0.2.0`; the status names the release; a new
  section "Upgrade from 0.1.0" lists what can break a build or a deployment (the new
  variants of `InvalidInput`, `EMAIL_FROM_NAME`, the subject and brand rule, the
  starter's client key). The new crates were already listed. No other file names
  `v0.1.0` for a consumer (the other install lines use `<tag>`). History is unchanged.
- No tag was made and nothing was pushed.

## Checks run

| Command | Result |
| --- | --- |
| `cargo fmt --check` | Pass |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Pass |
| The wasm32 clippy command of `ci.yml` (nine crates) | Pass |
| `cargo test --workspace --all-features --locked` | Pass, 435 tests, 0 failed |
| `cargo audit`, `cargo deny check` (workspace) | Pass |
| Starter: `cargo fmt --check`, `cargo clippy --locked --target wasm32-unknown-unknown --all-targets -- -D warnings` | Pass |
| Starter: `cargo audit`, `cargo deny --config ../../deny.toml check` | Pass; `cargo audit` shows one allowed warning: RUSTSEC-2026-0543, `chrono` 0.4.46 unmaintained, through `worker` 0.9.0, no fixed version |
| Starter: `E2E_PORT=8794 bash scripts/e2e.sh` (Mailpit on 18025 and 18026) | All 43 checks passed |
| `uv run crates/agent-surface/conformance/check.py http://127.0.0.1:8794` | OK: MCP 27 answers valid for four revisions; A2A card; UTCP manual and calls; OpenAPI 3.1 |
| `npm run mcp -- http://127.0.0.1:8794` | OK: modes auto, legacy and pinned 2026-07-28, with and without a token |

The server of the conformance scripts (`examples/serve.rs`) ran on 8794 only and was
stopped. Not checked: a deployed Worker, a real email, other MCP clients.
