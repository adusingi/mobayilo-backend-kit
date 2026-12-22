---
type: Review
title: "Fixes of review 19a: api-tokens, rate-limit and the mail gaps"
description: What was changed for each finding of security review 19a (H1, M1, L1 to L5, N1), with the tests that fail without each change and the gates that were run.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:39:08+09:00" }
---

# Fixes of review 19a

Review: [19a-tokens-limits-mail.md](19a-tokens-limits-mail.md). Ticket:
[19-review-v0-2-0.md](../tickets/19-review-v0-2-0.md). The decisions of the CTO session
are applied as given. `crates/agent-surface` is not changed.

## H1 and M1 — rate-limit

- `admit` takes `presented: Result<Option<P>, F>`, the result of the host's parser as
  it is (for example `TokenFormat::from_headers` of `api-tokens`). The lookup closure
  gets the parsed `P`. No text of a token goes through the crate.
- `Err(_)` counts the client at the outer level, then gives `Denied::UnknownToken`
  (401) without a lookup. A flood of malformed tokens is limited at the outer level.
  A host cannot forget this count: it has no `Err` branch to write before `admit`,
  because the parse result is the argument. The README says never to write
  `from_headers(..)?` before `admit`.
- README step 4 uses `api-tokens`: `from_headers` before `admit`,
  `sql::find_active(APP, &presented)` and `FindActive::accepted` in the lookup, and
  `TokenKey::new(&active.id().to_string())`. The table of step 5 now gives
  `Admitted::Token(active)`. "What the host must do itself" says that one parser
  decides "token or not" for the limit and for the authentication.
- The sample cannot drift: `crates/rate-limit/tests/readme_api_tokens` holds the code
  of steps 2 and 4 between markers, compiles it against `api-tokens` (a
  dev-dependency; the crate keeps no dependency), and a test checks that the README
  blocks are equal to it. A fake store runs `FIND_ACTIVE_TOKEN` with the meaning of
  its SQL, on rows that `sql::create` built: an active token, a revoked token and a
  token of another app.
- Tests: `tests/order.rs` (a malformed token counts at outer only and is never
  looked up; a flood is refused at outer) and `tests/readme_api_tokens` (active token
  at the token level by its row id; `bearer`, `BEARER` with two spaces, `X-API-Key`
  and `Basic` with `X-API-Key` reach the token level; revoked and other-app tokens
  are `UnknownToken`; four malformed headers count at outer only, with zero lookups;
  a store failure is `Denied::Lookup`).

## L1, L2, L3 — api-tokens README

- L1: "What the host must do itself" and steps 4 and 9 require one canonical
  principal: an opaque user id, or else the trimmed lower-case email address. The
  README says that the crate compares it byte for byte.
- L2: step 4 says what to do after an unknown outcome of a create: never show the
  token, do not retry with a new token, tell the owner that the key was maybe created
  and let the owner revoke it from the list. A retry of the same batch fails on the
  unique digest if the first one was stored.
- L3: "Import" names the exact shape (the prefix and exactly 32 base64url
  characters). Step 9 imports only active rows, maps old principals to the canonical
  one, and says how to handle a revoke in the old system after the import.
- No API was added.

## L4 — display text

- One rule per crate: `mail-delivery/src/display.rs` (sender name and subject) and
  `display_text` in `passwordless-email/src/check.rs` (brand, which is also in the
  subject). Refused: control characters, U+2028, U+2029, U+200B, U+FEFF, U+202A to
  U+202E, U+2066 to U+2069. Kept: U+200C, U+200D, U+200E, U+200F.
- `<`, `@` and quotes are allowed; "Risks you accept" of both READMEs says that the
  value goes in a JSON field and that the quoting of ZeptoMail is not verified.
- Tests: `mail-delivery/tests/display_text.rs` (each of the 13 characters in a sender
  name for both providers and in a subject; Persian ZWNJ, Devanagari ZWJ, LRM, RLM, an
  emoji ZWJ sequence and `Acme <admin@bank.example>, "x"` are kept), and
  `a_brand_with_bidi_zero_width_or_separator_characters_is_refused` in
  `passwordless-email`. The golden files of both emails are unchanged.

## L5 — EMAIL_FROM_NAME

- `MailTransport::from_vars`: an `EMAIL_FROM_NAME` that is empty or only white space
  counts as absent. Any other invalid value stays `InvalidInput::SenderName`.
- The CHANGELOG "Changed" section names the behaviour change and the new failure.
- Tests: `an_empty_or_blank_email_from_name_counts_as_absent` (`""`, spaces, a tab,
  a line break; both providers send no name) and
  `a_present_but_invalid_email_from_name_is_an_error` (a line break, U+202E, 81
  bytes).

## N1 — the digest CHECK

- `examples/api-tokens-sqlite/src/tests/schema.rs` writes rows by hand on real
  SQLite: a 31-, 33- and 0-byte BLOB and a text of 32 characters are refused, a
  32-byte BLOB is stored. Three mutations of `SCHEMA` were run (the whole `CHECK`
  removed, the `typeof` part removed, the `length` part removed): each fails the
  test. The other two survivors of N1 (`ClientKey` cap, the reply-to check in
  `Message::validate`) were not in the brief and are not changed.

## Gates

All run on this branch, all pass: `cargo fmt --check`; `cargo clippy --workspace
--all-targets --all-features --locked -- -D warnings`; the wasm32 clippy command of
`ci.yml`; `cargo test --workspace --all-features --locked`; `cargo audit` and
`cargo deny check` (workspace and starter); the starter's `cargo fmt --check` and
wasm32 clippy; `examples/worker-starter/scripts/e2e.sh` on ports 8790 and 18025 (43
checks passed).

## Not verified

- The README step 4 code ran only against the fake store, not against D1 or under
  `wrangler dev`.
- How ZeptoMail writes `from.name` with `<`, `@` or quotes in the `From` header (no
  real email was sent).
