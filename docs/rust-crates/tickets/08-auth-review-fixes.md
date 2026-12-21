---
type: Ticket
title: "08 — Fix the security review findings in sign-in and mail"
description: Close findings H1, M1, L1–L4 and the notes of the auth and mail security review.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["04"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:08:36+09:00" }
---

# 08 — Fix the security review findings in sign-in and mail

Part of [the map](../map.md). Source: [the review](../reviews/04-auth-mail.md). Each finding has a reproduction there; first turn each reproduction into a failing test, then fix.

## Scope

- **H1 (High) — parallel guesses pass the attempt limit; a correct code without a cookie is revealed.** Check the browser binding before the code. Reserve an attempt slot atomically before any comparison (one guarded `UPDATE … SET attempts = attempts + 1 WHERE … attempts < limit … RETURNING`); a request that gets no slot is refused without comparing. A success then consumes in the atomic batch as today. Every failure gives one identical refusal (same type, same timing class). Add a test that models D1 (no interactive transaction: each statement or batch is its own unit) with many concurrent guesses: at most 5 comparisons ever happen for one challenge.
- **M1 (Medium) — browser binding is per user, not per challenge.** Store the digest of the asking browser session in the challenge row; the code is valid only from that session. Decide and document the link rule: the link works in another browser only through an explicit confirm step that shows the email address (N2), never silently.
- **L1 — signed-in session lifetime capped by the pending session.** Separate the two lifetimes: a short pending session (the challenge window) and the host's signed-in lifetime.
- **L2 — lockout through the shared daily address limit.** Keep fail-closed, but make one client unable to block an address for a day: document and test the chosen rule (for example the per-client limit is reached first, and the per-address limit counts only distinct clients or has its own shorter window). State the remaining risk in the README.
- **L3 — `prune` never deletes `browser_sessions`.** Prune expired pending and signed-in sessions.
- **L4 — mail selection has no production guard.** Mailpit must be enabled explicitly (a setting such as `MAILPIT_ENABLED=true` together with `MAILPIT_URL`), and a host can declare production so that Mailpit is refused there with an explicit error. A blank token is an error, not "unset".
- **N1, N2.** README: `Referrer-Policy: no-referrer` on the confirm page; the confirm page shows the email address (login CSRF); the send limit is part of the issue step in the SQL contract so a host cannot skip it; constant-time comparison of the CSRF state.
- Update the README integration steps, the CHANGELOGs and the SQLite example to the fixed contract.

## Done when

- [x] Each of H1, M1, L1, L3, L4 has a test that failed before the fix and passes after it
- [x] All gates of the map pass on this branch (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] `## Outcome` written, with the rule chosen for L2 and for links in another browser

## Outcome

Branch `fix/rust-crates-auth-review`, eight local commits after `42d5677`. Method: each
reproduction was first written against the old API and run red (output below); then the
contract changed, the test was ported to the new API, and it passes. Toolchain rustc 1.99.1.

### Findings

| Finding | Test (passes now) | Red on the old code | Fix | Residual risk |
| --- | --- | --- | --- | --- |
| H1 | `h1_parallel_guesses_compare_at_most_five_proofs_and_reveal_nothing`, `h1_any_interleaving_compares_at_most_the_attempt_limit` (example, `tests/d1_model.rs`) | `guesses=1000 comparisons=1000 attempts_in_db=1 reply_kinds=["authorization-denied", "contended", "invalid"]` | Reserve, then compare: a guarded `UPDATE … attempts = attempts + 1 … attempts < attempt_limit … RETURNING` with a random marker; only `Reserve::reserved` makes a `Reservation`, and `evaluate` consumes it. The code reservation finds the row by the pending digest, so a proof from another browser is never compared. One `Verdict::Refused`; the example has one `RedeemOutcome::Refused`. | A proven proof runs the redeem batch, a wrong one does not (timing). That shows only a success, or a claim on a challenge that is already consumed or expired. A right code that arrives after 5 other proofs is refused (documented). |
| M1 | `m1_the_code_works_only_in_the_browser_that_asked_for_it`, `m1_a_link_in_another_browser_needs_the_confirmed_address` | the victim's code with the attacker's pending session returned `Authenticated` | `issue` makes a `PendingSession`; the challenge stores its SHA-256 (`session_digest`, unique). There are no pending rows in `browser_sessions`. A request from another browser no longer supersedes the owner's challenge. | A leaked link is a 10-minute, single-use bearer credential after the confirm click. The challenge id alone shows the principal on the confirm page. |
| L1 | `l1_the_signed_in_session_is_not_capped_by_the_pending_session` | `left: 1797854521, right: 1800445921` (expired with the 60 s pending session) | The challenge is the pending session; `INSERT_SIGNED_IN_SESSION` uses the requested expiry. | The host chooses the session lifetime; the crate sets no maximum. |
| L2 | `l2_one_client_cannot_lock_an_address_out_for_another_client` | `left: Refuse(LimitReached), right: Send` | See the rule below. | An attacker with 3 clients can block a new client of the owner for up to a day. |
| L3 | `l3_prune_deletes_dead_sessions_and_their_causes` | `left: [1, 2, 3], right: [3]` | `prune` returns 4 statements: challenges, sends, the causes of the sessions to delete, then the sessions that expired or were retired more than a day ago. | None known. |
| L4 | `l4_mailpit_url_alone_does_not_select_mailpit`, `l4_a_blank_token_is_an_error`, `l4_production_refuses_mailpit` (`mail-delivery/tests/selection.rs`) | "Mailpit was selected without an explicit enable flag"; "a blank token fell through" | `from_vars(var, namespace, Deployment)`; Mailpit needs `MAILPIT_ENABLED=true`; `MailpitInProduction`, `MailpitDisabled`, `MailpitSwitch` errors; a blank token is `Credential`. | A host that declares `Development` in production gets Mailpit if both variables are set. |

**Proof of the bound (H1).** Only `RESERVE_CODE_ATTEMPT` and `RESERVE_LINK_ATTEMPT` change
`attempts`, each by `+ 1` under `attempts < attempt_limit`; no statement lowers it; the schema
also has `CHECK(attempts <= attempt_limit)` (contract scan:
`only_a_reservation_counts_an_attempt_and_none_takes_one_back`). Only these two statements
return a proof digest (`only_a_reservation_returns_a_proof_digest`). A `Reservation` needs the
marker that its own statement wrote, and `evaluate` takes it by value. So the number of
comparisons is at most the number of increments, which is at most `attempt_limit`. The D1
model runs each request as a state machine with one unit per step: the old worst case
(breadth-first, 1 000 requests) and 24 seeded random interleavings. Each case compares at most
5 proofs, ends with `attempts = 5`, has at most one session, and gives only `Refused` to every
other request. A mutation that removed the guard from `RESERVE_CODE_ATTEMPT` made both tests fail.

### Rules chosen

- **L2.** Address limits count per address **and** client: 3 an hour, 10 a day. Client limits
  stay at 10 an hour and 50 a day. New: 3 different clients per address per day; a client
  that already caused a send that day is not new. Only the same browser's previous challenge
  is superseded. Guessing bound: at most 30 challenges × 5 = 150 compared guesses per address
  per day.
- **Links in another browser.** A code works only in the browser that asked. A link works in
  any browser, but only through a confirm page: `GET` shows "Sign in as <address>?" with one
  `POST` button (hidden `id`, `token`, `principal`; no script). It sends
  `Referrer-Policy: no-referrer`, `Cache-Control: no-store` and
  `Content-Security-Policy: frame-ancestors 'none'`, and nobody logs the query. The neutral
  page is shown when `select_link_target` finds nothing. `reserve_link` reserves nothing
  unless the posted principal is the challenge's. The README has the exact page.
- **N1, N2.** The send limit is step 1 of `sql::issue`, so a refused send issues nothing.
  `csrf_matches` compares the CSRF state with `subtle`. The confirm page rule is above.

### Contract and API changes

`issue` returns `(ChallengeRecord, DeliverySecrets, PendingSession)`. `sql::issue(record,
&SendSubject, previous_pending, now)` returns 3 statements. New: `sql::reserve_code`,
`sql::reserve_link`, `Reserve`, `ReservedRow`, `Reservation`, `Verdict`,
`sql::select_link_target`, `session_digest`, `csrf_matches`, and the schema columns
`session_digest`, `reservation` and `passwordless_sends.challenge_id`.
`evaluate(keys, reservation, now)`. `sql::redeem(proposal, rotation)` returns 3 statements, with
no revision guard. `SendLimits::new` takes 5 limits. Removed: `Transition`, `Refusal`,
public `Proof`, `ChallengeRecord::restore`, `SELECT_CHALLENGE`, `RECORD_WRONG_ATTEMPT`,
`INSERT_BROWSER_SESSION`, `RETIRE_BROWSER_SESSION` and their builders, and the standalone
`sql::record_send`. Example: `RedeemOutcome` is `Refused | Authenticated`, the request
holds `Presented::{Code, Link}`, and `issue_challenge` and `link_target` replace
`insert_challenge`, `create_browser_session` and `record_send`. mail-delivery: `from_vars`
takes a `Deployment`. Also found and fixed during the work: reservation markers are 53-bit,
so that D1 (which binds JavaScript numbers) returns them exactly.

### Tests changed with the contract (none removed or weakened)

- Pure tests use reservations instead of `restore`. The scope, expiry, five-attempt and
  over-limit cases keep their meaning; `ScopeMismatch`, `Expired` and `AttemptsExhausted`
  are now the one `Refused`.
- Example: the reply assertions (`InvalidProof`, `Contended`, `AuthorizationDenied`,
  `Refused(reason)`, `Unavailable`) became `Refused` (H1 asks for one refusal); the attempt
  counts are now asserted in the database. `counts` tuples went from `(_, 1, _)` to
  `(_, 0, _)` on failure, because there is no pending row. The "authorization" rollback case
  is now `a_code_from_another_browser_is_refused_without_a_comparison`, which also asserts
  zero attempts. The stale-batch test replays the same redeem batch.
- `address_and_client_limits_are_separate_and_counted_per_hour` became
  `address_client_client_and_address_limits_are_separate_and_counted_per_window`: another
  client now has its own budget. The parallel-send race now uses one client, plus a new
  race for the client cap.
- mail-delivery: the Mailpit cases set `MAILPIT_ENABLED=true`. The blank-token case moved
  from `not_configured_is_explicit_and_never_sends` to `l4_a_blank_token_is_an_error`.

### Gates

| Command | Result |
| --- | --- |
| `cargo fmt --check` | Pass |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Pass |
| `cargo clippy -p passwordless-auth -p mail-delivery --lib --target wasm32-unknown-unknown -- -D warnings` | Pass |
| `cargo test --workspace --all-features` | Pass: 114 (97 before; passwordless-auth 16 → 22, passwordless-sqlite 19 → 27, mail-delivery 33 → 36) |
| `cargo audit` | Pass |
| `cargo deny check` | Pass |
| `RUSTDOCFLAGS="-D warnings" cargo doc` (the three packages) | Pass (extra check) |

No file is over 300 lines (largest `d1_model.rs`, 230). No new dependency; `Cargo.toml` and
`Cargo.lock` of the workspace are unchanged. The Wasm size in the README was measured before this
ticket; ticket 05 measures it again.

