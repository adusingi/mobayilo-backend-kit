---
type: Ticket
title: "12 — Sign-in hardening after the third review"
description: Close findings M1, L1–L4 and the notes of the third-round sign-in review, then freeze the contract for the first release.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["10"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:50:09+09:00" }
---

# 12 — Sign-in hardening after the third review

Part of [the map](../map.md). Source: [the third-round review](../reviews/10-auth-recheck-2.md). Test first. This is the last fix round before the owner's acceptance: after it, the remaining risks are stated in the README, not fixed.

## Decisions (CTO, for the owner, 2026-12-22 — the owner can change them)

- **Codes are rationed, links are not.** A 6-digit code can be guessed at a rate that scales with the number of accounts; a link cannot. Defaults: at most 3 mails with a code per address per day (15 guesses), then link-only mail. Reason: a real user rarely needs more than 3 codes a day, and link-only mail still signs the user in.
- **An app-wide cap on code mails.** A host setting, default 1,000 mails with a code per hour for the whole application; past it every mail is link-only until the window passes. Reason: it bounds the mass attack of review finding M1 whatever the number of attacking clients.
- **A host can turn codes off** (`CodePolicy::LinkOnly`): then no guessable secret exists at all.

## Scope

- **M1 (Medium) — no limit for the whole application.** Implement the three decisions in the pure policy and in the SQL contract (the app-wide counter is part of the issue batch, fail closed to link-only, never to "send with code"). Recompute and state in the README: guesses per address per day, per principal per day, and the worst-case takeovers per day for an application of N accounts under the app-wide cap, as a formula and two worked examples. State bounds for a sliding 24-hour period, not an average (N2).
- **L1 — "sign out everywhere" leaves open challenges.** It also consumes the principal's open challenges, in the same batch.
- **L2 — `requested_expires_at` in milliseconds is accepted.** Validate it as Unix seconds and cap the session lifetime (host setting with a hard maximum); the challenge lifetime also gets a hard maximum (N3).
- **L3 — a host can read the nonce from the wrong place.** The crate parses the raw `Cookie` header itself and takes the form body field separately; the types make "nonce from the cookie" and "nonce from the form" distinct and non-interchangeable; `open_confirm` cannot be called from the POST path (typestate or separate functions that take the method).
- **L4 and notes.** One confirm cookie per challenge (N5: name includes the challenge id) so two open links do not break each other; README: the confirm button names the address, guidance for mail scanners that submit forms, no link token in logs (guidance for Cloudflare log settings), the clock difference between Worker and database.
- Update README, CHANGELOG and the SQLite example. Then mark the contract as frozen for the first release in the README.

## Done when

- [x] M1, L1, L2, L3 each have a test that failed before the fix and passes after it
- [x] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] README has a "Risks you accept" section listing the residual risks of the third review in plain words
- [x] `## Outcome` written with every contract change and the stated bounds

## Outcome

Branch `fix/rust-crates-auth-hardening`, five local commits after `5c63a5e`. Method: a
red reproduction of each finding was written against the ticket 10 API at `5c63a5e`
(a throwaway test file, not committed) and run: all five assertions failed (output
below). Each fix was then committed together with the test, ported to the new API
where the API changed, in one commit that names the finding. Each new guard was also
mutated once by hand: every mutation made at least one test fail.

### Findings

| Finding | Test (passes now) | Red before | Fix | Residual risk |
| --- | --- | --- | --- | --- |
| M1 | `m1_a_fourth_code_mail_to_an_address_in_a_day_is_link_only`, `m1_past_the_app_wide_cap_every_mail_is_link_only`, `m1_the_link_only_policy_never_sends_a_code`, `m1_the_bounds_of_a_sliding_day_hold_as_the_readme_states`; unit tests `m1_*` in `tests/limits.rs` | `[Code, Code, Code, Code]` (expected a link-only 4th); `Code` after 1 000 code mails of the app in the hour | Code ration 3 per address and per principal per sliding day (was 10); app-wide ration of code mails per sliding hour (`with_app_code_mails_per_hour`, default 1 000) counted inside `RECORD_SEND` (`?13`), step 1 of the issue batch; `CodePolicy::LinkOnly` binds 0 for both rations and `decide` drops the code. Past a ration, or on any single row other than `1`, the email is link-only; only the mail caps refuse; a storage error refuses (no challenge was stored, so a link-only email would not work). | About 0.12 takeovers a day on average for any app size (see bounds); an attacker can switch codes off for everyone for an hour (links still work). |
| L1 | `l1_sign_out_everywhere_ends_the_open_challenges_of_the_principal`, `l1_a_redeem_batch_after_sign_out_everywhere_changes_nothing` | a stolen link signed in after "sign out everywhere" | `retire_principal_sessions` returns one batch of two statements: `RETIRE_PRINCIPAL_SESSIONS` and the new `CONSUME_PRINCIPAL_CHALLENGES` (database clock). A redeem batch that runs later loses its claim. | A redeem that committed before the batch made a session that the batch retires; nothing left known. |
| L2 (and N3) | `l2_a_session_lifetime_in_milliseconds_is_refused_and_every_session_ends`; unit `l2_challenge_and_session_lifetimes_have_hard_maxima` | a redeem with `requested_session_expires_at` in ms signed in | `SessionRotation::lifetime: SessionLifetime` (1 s to `MAX_SESSION_LIFETIME` = 400 days, a `Duration`) replaces `requested_expires_at`; the expiry is the database clock plus `?6`. `ChallengePolicy::new` refuses a lifetime above `MAX_CHALLENGE_LIFETIME` (1 hour). | The host chooses the lifetime; a 400-day stolen cookie lives 400 days unless signed out. |
| L3 | `l3_a_host_that_takes_the_nonce_from_the_form_signs_no_one_in`; unit `l3_*` in `tests/request.rs` | the attacker was signed in when the host passed the form nonce as the cookie nonce, and (separate run) when the `POST` handler opened the page again | `LinkConfirmation::from_post(method, cookie_header, form_body)` parses the raw `Cookie` header and the urlencoded body itself; cookie nonce and form nonce are distinct private types (`CookieNonce::bind(&FormNonce)`), compared with `subtle`; `open_confirm(app, purpose, method, query, now)` parses the raw query and refuses every method but `GET`; `from_post` refuses every method but `POST`. | A host that fabricates a `Cookie` header from the form on purpose can still defeat it. |
| L4 | — (README) | — | README: the button names the address; keep it disabled until a user action on the page (double-click guard). | Not enforceable by the crate; listed in "Risks you accept". |
| N1 | — | — | `decide` documents that it trusts its slice. | Listed in "Risks you accept". |
| N2 | see M1 | — | Bounds stated for any 24-hour window and on average. | — |
| N4 | — (README) | — | README: no token in logs, Cloudflare log sources named, mail scanners. | Listed in "Risks you accept". |
| N5 | `n5_a_forced_confirm_page_does_not_break_the_open_one`; unit `n5_two_open_links_in_one_browser_keep_their_own_confirm_cookie` | — | Cookie name `CONFIRM_COOKIE_PREFIX` + challenge id, validated as a lowercase UUID before it goes into the name. | — |

Red output (abridged): `left: [Code, Code, Code, Code] right: [Code, Code, Code, LinkOnly]`;
`left: Code right: LinkOnly`; `panicked … "link after sign-out"`; `panicked … "ms
expiry"`; `panicked … "form as cookie"`; `panicked … "open in POST"`.

### Stated bounds (defaults; README "Send limits and bounds")

R = 3 code mails per address and principal per sliding day, C = 1 000 code mails per
app per sliding hour, A = 5 attempts, L ≤ 1 hour, chance 10⁻⁶ per guess.

- Per address and per principal: ≤ 2 · R · A = 30 compared guesses in any 24-hour
  window, ≤ 15 a day on average, ≤ 5 490 a year (chance ≤ 0.55 %).
- Whole app: ≤ 25 · C · A = 125 000 guesses in any 24-hour window, ≤ 120 000 a day on
  average, whatever the number of attacking clients.
- Takeovers for N accounts: in any window T ≤ A · min(25 · C, 2 · R · N) · 10⁻⁶; on
  average per day T ≤ A · min(24 · C, R · N) · 10⁻⁶. N = 1 000: ≤ 0.015 a day (window
  0.03). N = 1 000 000: ≤ 0.12 a day (window 0.125). `LinkOnly`: 0.
- Emails per address ≤ 50 a day (≤ 3 with a code); per client ≤ 50.

The SQLite test checks 2 · R per address and 25 · C for the app on real sends at the
window edges, and the two worked examples.

### Contract changes

`SendLimits`: default code ration 3; `with_app_code_mails_per_hour`,
`app_code_mails_per_hour`, `with_code_policy`, `code_policy`; new `CodePolicy`,
`DEFAULT_APP_CODE_MAILS_PER_HOUR`; `decide` gives link-only for a single unexpected
value. `RECORD_SEND` 13 parameters; index `passwordless_sends_codes`.
`retire_principal_sessions` → `[Statement; 2]`; new `CONSUME_PRINCIPAL_CHALLENGES`.
`SessionRotation::requested_expires_at` → `lifetime: SessionLifetime`; new
`SessionLifetime`, `MAX_SESSION_LIFETIME`, `MAX_CHALLENGE_LIFETIME`;
`INSERT_SIGNED_IN_SESSION` `?6` is the lifetime. `open_confirm(app, purpose, method,
query, now)`; `OpenConfirm::identifier`, `link_token`; `LinkConfirmation::from_post`
replaces `new`, `clear_cookie`, no lifetime parameter; `CONFIRM_COOKIE_PREFIX`
replaces `CONFIRM_COOKIE`; `Error::InvalidRequest`. Example: `confirm_page(pool, app,
purpose, method, query, now)`, `ConfirmPage::set_cookie`, `Presented::Link { method,
cookie_header, form_body }` (no longer `Copy`), `RedeemRequest::session_lifetime`.

### Tests changed with the contract (none removed or weakened)

- `only_one_returned_row_allows_a_send_and_it_says_whether_a_code_goes`: `[2]` and
  `[-1]` now give a link-only send (was a refusal); `[1, 1]` still refuses.
- `a2_past_the_code_cap_…`, `n3_the_code_cap_holds_per_principal_…`,
  `l2_one_client_cannot_lock_an_address_out_…`: the code ration is 3, so 3 code mails
  then link-only; the mail cap of 50 and the owner's link-only mail are unchanged.
- `l1_the_signed_in_session_is_not_capped_by_the_pending_session`: asserts the expiry
  is 30 days after the database clock (a range) instead of an exact host value.
- `a4_sign_out_everywhere_…`: runs the two-statement batch.
- `a1_the_link_reservation_binds_the_nonce_…` and every link test: build the raw
  `Cookie` header and form body (the example's `link()` takes the cookie from
  `ConfirmPage::set_cookie`); the forged cases are the same plus "another cookie only".
- `every_builder_binds_every_numbered_parameter`, `only_a_reservation_counts_…`,
  `now_in_milliseconds_is_refused`, `cookies_carry_the_host_prefix_and_lax`: new
  statements and the new signatures.

### Gates

`cargo fmt --check`; `cargo clippy --workspace --all-targets --all-features -- -D
warnings`; `cargo clippy -p passwordless-auth --lib --target wasm32-unknown-unknown --
-D warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc`; `cargo audit` (195 crates, no
advisory); `cargo deny check` (advisories, bans, licenses, sources ok) all pass.
`cargo test --workspace --all-features` passes: passwordless-auth 26 → 35 plus 2
doctests, passwordless-sqlite 39 → 48. Largest file 299 lines (README). No new
dependency; `Cargo.toml` and `Cargo.lock` unchanged.
