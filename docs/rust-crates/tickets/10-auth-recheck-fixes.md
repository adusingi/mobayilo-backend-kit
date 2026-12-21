---
type: Ticket
title: "10 — Fix the second-round review findings in sign-in"
description: Close findings A1–A5 and the notes of the second-round sign-in review.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["08"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:21:23+09:00" }
---

# 10 — Fix the second-round review findings in sign-in

Part of [the map](../map.md). Source: [the second-round review](../reviews/08-auth-recheck.md). Test first: each finding gets a test that fails before its fix.

## Scope

- **A1 (Medium) — login CSRF through the link confirm step.** The confirm `GET` sets a one-time nonce cookie (`__Host-` prefix, `HttpOnly`, `Secure`, `SameSite=Lax`); the confirm `POST` must carry the matching nonce in the form, checked in constant time, and the host checks `Sec-Fetch-Site`/`Origin`. Put the nonce digest into the `reserve_link` contract so a host cannot skip it: no matching nonce, no reservation. Correct the README claim.
- **A2 (Medium) — cheap lockout.** Past the per-address cap for challenges that carry a code, do not refuse: issue a **link-only** challenge (no code, so nothing to guess), up to a separate, higher per-address mail cap that bounds mail bombing; only past that cap refuse. The guessing bound for codes stays as today; state both bounds, and the bound across several addresses of one principal (N3), in the README.
- **A3 (Low) — late redeem.** The redeem claim uses the time of the redeem batch, not of `evaluate`; a proposal is single-use.
- **A4 (Low) — sign-out.** Add the sign-out statements (retire the session; correct order for the foreign key) and "sign out everywhere" for a principal.
- **A5 (Low) — test gaps.** Add the tests that kill the three SQL-guard mutations named in the review, including "supersede keeps its browser binding".
- **Notes.** N1: the reservation marker is not readable by a plain `SELECT` contract path, or document why forging needs deliberate misuse and add a test. N2: using up the 5 attempts by challenge id — the link path counts attempts separately from the code path, so a stranger with the id cannot kill the owner's code. N4: `__Host-` prefix on the pending cookie and a CSRF guard on the issue form in the documented contract. N5 (mail-delivery README): the deployment comes from an explicit setting, never from `cfg!(debug_assertions)`. README: `now` is in seconds; give the exact conversion for a Worker.
- Update README, CHANGELOG and the SQLite example to the fixed contract.

## Done when

- [x] A1–A5 each have a test that failed before the fix and passes after it
- [x] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] `## Outcome` written with every contract change and the stated bounds

## Outcome

Branch `fix/rust-crates-auth-recheck`, nine local commits after `ede7aa7`. Method: each
reproduction was written against the code at `ede7aa7` and run red (output below). Then
the fix and the test, ported to the new API where it changed, went into one commit that
names the finding. A5 asks for tests, not a fix: each new test passes on the code and
fails when its guard is mutated.

### Findings

| Finding | Test (passes now) | Red before | Fix | Residual risk |
| --- | --- | --- | --- | --- |
| A1 | `a1_a_forged_confirm_post_reserves_nothing`, `a1_the_link_reservation_binds_the_nonce_only_when_cookie_and_form_match`, `d1_link_path_strangers_and_forgers_never_reach_the_code_or_a_session` | the cross-site `POST` of id, token and principal signed in | `sql::open_confirm` (one `UPDATE`) needs id **and** SHA-256 of the token (`link_lookup`), stores the digest of a one-time nonce, returns the principal. `LinkConfirmation::new` compares cookie and form nonces with `subtle`; `RESERVE_LINK_ATTEMPT` requires `confirm_digest = ?7` and clears it. `__Host-` `SameSite=Lax` cookie helpers and `request_is_same_origin`. | A holder of the whole link can replace the nonce of an open confirm page (only the newest page works); he can sign in anyway. The host must still render the page and send its headers. |
| A2 | `a2_past_the_code_cap_the_owner_gets_a_link_and_only_the_mail_cap_refuses`, `n3_the_code_cap_holds_per_principal_across_addresses` | `[true, true, true, false]`: the owner's 4th client was refused | `RECORD_SEND` returns `with_code`; past 10 code mails per address **or** principal a day the email is link-only (code limit 0); refused only past 50 mails per address a day. `decide` consumes the `IssuedChallenge`; only `Send(Delivery)` releases code, link and pending cookie. | About 50 requests from ≥ 5 clients block new mails to one address for a day; every one of them holds a working link for the owner. |
| A3 | `a3_a_late_redeem_batch_is_refused_at_the_time_of_the_batch`; `compile_fail` doctest on `sql::redeem` | `[1, 1, 1]`: the late batch signed in | The claim and the session insert use the database clock (`strftime('%s','now')`); `redeem` takes the `ConsumeProposal` by value and returns `Redeem`. | Database and Worker clocks may differ by seconds. The doctest cannot be red on the old API (it does not compile there either); the type now enforces single use. |
| A4 | `a4_sign_out_retires_the_session_and_it_is_found_no_more`, `a4_sign_out_everywhere_retires_every_session_of_the_principal_only` | the `DELETE` failed on the foreign key and the session stayed valid | `RETIRE_SESSION`, `RETIRE_PRINCIPAL_SESSIONS` and builders (database clock); `prune` deletes causes, then sessions. | The host must call them and clear the cookie. |
| A5 | `a5_asking_again_supersedes_only_the_same_browsers_challenge`, `a5_a_redeem_batch_on_an_expired_challenge_changes_nothing`, `a5_an_expired_link_reserves_nothing_and_counts_no_attempt` | each fails with its mutation (supersede `?2 IS NOT NULL`; no expiry in the claim; no expiry in the link reservation) | Tests only. Also checked by mutation: nonce guard, `link_lookup` guard, principal code cap and mail cap each make a test fail. | None known. |
| N1 | `n1_a_row_from_a_plain_select_is_not_a_reservation` | — | Documented: the marker stops mistakes, not deliberate forgery. | A host that copies the bound marker can forge. |
| N2 | `n2_link_guesses_by_identifier_do_not_use_up_the_code` | five wrong links by id refused the owner's code | `link_attempts`/`link_attempt_limit`; the id alone cannot open the confirm page. | None known. |
| N3 | see A2 | — | Principal digest made inside `issue`; code cap per principal. | Population bound below. |
| N4, N5 | `cookies_carry_the_host_prefix_and_lax`, `a_form_is_accepted_only_from_the_same_origin` | — | `PENDING_COOKIE`/`CONFIRM_COOKIE` with `__Host-`; same-origin check documented on every form. mail-delivery README: deployment from a fail-closed setting. | — |
| Time | `now_in_milliseconds_is_refused` | — | Every builder (and `prune`) refuses `now` outside `0..LATEST_UNIX_SECONDS` (10^11). | — |

### Stated bounds (defaults, per day; README "Send limits and bounds")

- Compared code guesses per address: ≤ 10 × 5 = 50 (chance ≤ 5 × 10⁻⁵, about 1.8 % a year).
- Per principal with several addresses: ≤ 50 in total.
- Emails per address: ≤ 50, ≤ 10 with a code. Emails per client: ≤ 50.
- K clients: ≤ 250 · K guesses; 65 536 clients give about 16 takeovers a day over ≥ 330 000 addresses.

### Contract changes

`issue` → `IssuedChallenge`; `SendLimits::decide(issued, Result<&[i64], E>)` →
`SendDecision::Send(Box<Delivery>) | Refuse`; `DeliverySecrets::code()` → `Option<&str>`;
`SendLimits::new` takes 6 limits (`code_mails_per_day`, `mails_per_address_per_day`
replace `clients_per_address_per_day`); `sql::issue(record, send, previous)` (no `now`);
`RECORD_SEND` has 12 parameters and `RETURNING with_code`. `SELECT_LINK_TARGET` and
`select_link_target` removed; new `OPEN_CONFIRM`, `open_confirm`, `OpenConfirm`,
`LinkConfirmation`; `reserve_link(app, purpose, &LinkConfirmation, now)`.
`sql::redeem(proposal, &rotation)` → `Redeem::statements()`; `ConsumeProposal::consumed_at`
removed; `CONSUME_CHALLENGE` has 4 and `INSERT_SIGNED_IN_SESSION` 6 parameters.
`sql::prune` → `Result`. New: `RETIRE_SESSION`, `RETIRE_PRINCIPAL_SESSIONS`, `web`
helpers, `LATEST_UNIX_SECONDS`, `ChallengeRecord::issued_at`. Schema: `link_lookup`,
`link_attempts`, `link_attempt_limit`, `confirm_digest`; sends `principal_digest`,
`with_code`, index; `attempt_limit >= 0`. Example: `confirm_page` replaces `link_target`;
`Presented::Link` carries both nonces.

### Tests changed with the contract (none removed or weakened)

- `five_wrong_attempts_then_the_right_code_creates_no_session`: after five wrong codes
  the link now works (separate link attempts, N2); the code is still refused.
- `a_replayed_redeem_batch_changes_nothing`: one proposal now builds one batch; the test
  runs that same batch twice (the second is refused, nothing changes).
- `address_client_client_and_address_limits_…` became
  `address_client_client_code_and_mail_limits_are_separate_and_counted_per_window`;
  `l2_…` now expects a link-only email for the owner; the send tests compare
  `Code | LinkOnly | Refused`.
- `only_one_written_row_allows_a_send` became
  `only_one_returned_row_allows_a_send_and_it_says_whether_a_code_goes`;
  `only_a_reservation_counts_an_attempt_…` also scans `link_attempts`.
- Link tests open the confirm page first (`m1_…`, races, rollback, restart, eight-way);
  `ConsumeProposal::consumed_at` assertion removed with the getter.

### Gates

`cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D
warnings`, wasm32 clippy of `passwordless-auth` and `mail-delivery`, `cargo audit`,
`cargo deny check`, and `RUSTDOCFLAGS="-D warnings" cargo doc` pass. `cargo test
--workspace --all-features` passes: passwordless-auth 22 → 26 plus 2 doctests,
passwordless-sqlite 27 → 39, mail-delivery 36. No file over 300 lines (largest 230).
No new dependency; `Cargo.toml` and `Cargo.lock` unchanged.

