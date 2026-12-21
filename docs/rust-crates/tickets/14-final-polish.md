---
type: Ticket
title: "14 — Final fixes after the acceptance reviews"
description: Close finding F1 of the final payments review and the small findings of both final reviews, and complete the "Risks you accept" lists.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["12", "13"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T07:49:53+09:00" }
---

# 14 — Final fixes after the acceptance reviews

Part of [the map](../map.md). Sources: [final sign-in review](../reviews/12-auth-final.md), [final payments review](../reviews/13-payments-final.md). Test first. Small, precise changes only: no redesign. The CTO session verifies this ticket itself; no further review round follows.

## Scope — payments

- **F1 (Medium) — a Stripe error answer marks the row `held`.** A non-2xx answer, or a body that is not a subscription object (Stripe error JSON for 429, 5xx, 401), is an `Err` that the host retries; it never becomes `Hold`. The parser takes the HTTP status. The reference refresh handler in `examples/payments-sqlite` follows. Tests: 429, 500, 401 error bodies leave the row unchanged and `access` still answers `RefreshFirst`.
- **F2** `access` asks for a refresh (bounded: at most once per stated interval, from a stored database time) for a row denied on `past_due`, so a lost recovery event is repaired; state the remaining risk.
- **F5** a readable Stripe dispute event always wins over an operator's `resolve_dispute`.
- **F6** `SELECT_REVIEW` lists open disputes.
- **F7** add tests that fail for the four surviving mutations (revision guard of `HOLD_SUBSCRIPTION`, refund rounding, SQL user/customer guard, "other purchase holds the PaymentIntent").
- **Notes** F4: correct the README sentence "the types allow no other order". F7b: correct the "one Stripe call per write" claim. F8: `access` compares the window against a time the docs name precisely (state the clock-difference bound). F9: pin the error codes of the `compile_fail` doctests.
- Add the reviewer's five additions to "Risks you accept".

## Scope — sign-in

- **L2 — `LinkOnly` needs the same `SendLimits` in two calls.** The policy is given once: the value that builds the issue statements is the only source of the code limit, so two different values cannot occur in safe code. Test: the review's reproduction no longer compiles or no longer accepts a code guess.
- **N1** the cookie-header parser accepts only the characters of a real `Cookie` header value; a crafted form body passed as the header binds nothing. Correct the test name that claims too much. **N2** a size limit on the header and the form body (refuse above it). **N4** tests for the four surviving mutations (expiry check of the code reservation, the address ration, exact cookie-name match). **N5** the confirm cookie lives as long as its challenge.
- **L1** correct "Risks you accept": the link-only denial lasts as long as the attack runs; no limit counts all mails of one application (state it, and name the host-side control: a rate limit per client in front of the sign-in route). N3: state the cookie-jar note.

## Done when

- [x] F1 and L2 each have a test that failed before the fix and passes after it
- [x] The surviving mutations named in both reviews now fail a test
- [x] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] "Risks you accept" completed in each README; `## Outcome` written with every contract change

## Outcome

Branch `fix/rust-crates-final-polish`, commits `0a6bd14` to the docs commit of this
record. F1 and L2: the test was written first and failed on the old code (F1: answer
`Accept` and `held` after a 429; L2: `mailed=false, guessable=true`), then changed to
the new signature in the fix commit. F2, F5, F6 and N1 also failed first. Each
surviving-mutation test was run once with its mutation applied by hand
(`target/scratch/t14/mutate*.py`, sources restored) and failed.

| Finding | Test | Fix | Residual risk |
| --- | --- | --- | --- |
| F1 | `payments-sqlite` `f1_a_stripe_error_answer_never_holds_a_row_whose_period_ended`, `f1_a_stripe_error_answer_never_holds_an_unsettled_row`, `f1_a_2xx_body_that_is_not_a_subscription_is_a_failure`; crate `f1_an_error_status_or_error_body_is_a_retry_never_a_hold`, `f1_a_2xx_subscription_that_cannot_be_stored_still_holds` | The parsers take the HTTP status. Non-2xx, or a body whose `object` is not `subscription`, is the new `Error::ProviderAnswer` (`Retry`); nothing is written; `access` still answers `RefreshFirst`. The reference `fetch` returns `(status, body)`. | A host that passes 200 for every answer still gets `Err` for Stripe's error JSON (the object check), but not for a 2xx subscription body of another request (README: "bytes of your own call"). |
| L2 | `passwordless-sqlite` `l2_the_issue_batch_alone_decides_whether_a_code_exists`; `compile_fail,E0599` doctest on `IssuedChallenge::decide` (the review's reproduction no longer compiles) | `SendLimits::decide(self, issued, rows)` → `IssuedChallenge::decide(self, rows)`: the `SendSubject` limits of the issue batch are the only source of the policy, so a code is mailed exactly when the challenge compares code guesses. | A forged `[1]` slice on a `LinkOnly` batch mails a code that is never compared (no effect). |
| F2 | `f2_a_lost_recovery_asks_for_a_refresh_once_the_window_denies`, `f2_the_recheck_is_bounded_by_the_last_write`, crate `f2_a_denied_past_due_row_asks_for_a_refresh_once_a_day_after_its_last_write` | Column `written_at` (database clock of every write); `access` answers `RefreshFirst` for `past_due` outside its window when `now - written_at > PAST_DUE_RECHECK_SECONDS` (1 day), also with `Deny`. | A payer waits up to a day after the last write; a lost recovery from `unpaid` is not rechecked (stated). |
| F5 | `f5_a_readable_stripe_result_wins_over_an_operator_close`, `f5_an_unreadable_event_does_not_undo_an_operator_close` | `operator_closed` column; `RESOLVE_DISPUTE` sets it; the next readable `UPSERT_DISPUTE` takes Stripe's status and clears it. | Without a readable event a wrong operator close stands (stated). |
| F6 | `f6_a_dispute_before_the_binding_is_a_review_row` | `SELECT_REVIEW` lists open and lost disputes. | A lost dispute stays listed (stated). |
| F7 / N4 | `f7_a_hold_after_an_interleaved_write_holds_nothing` (M15), `f7_a_refund_share_is_rounded_for_the_merchant` (M5), `f7_the_upsert_never_moves_a_subscription_to_another_user_or_customer` (M20, and the customer guard), `f7_a_paymentintent_held_by_another_purchase_binds_nothing` (M1); `n4_a_code_reservation_on_an_expired_challenge_returns_no_row`, `n4_one_address_with_several_principals_gets_at_most_three_codes_a_day` (ration removed and 1-hour window), `l3_form_values_are_percent_decoded_and_cookies_parsed_exactly` (prefix match) | Tests only. | — |
| N1, N2 | `n1_a_crafted_text_plain_body_binds_nothing_even_as_the_cookie_header` (failed first), `n1_a_cookie_header_with_a_control_byte_binds_nothing`, `n2_a_body_or_cookie_header_above_its_limit_is_refused` | Body: only urlencoded-serializer bytes, at most `MAX_CONFIRM_FORM_BYTES` (4 KiB); `Cookie` header at most `MAX_COOKIE_HEADER_BYTES` (32 KiB), a control byte binds nothing. Test renamed (below). | A site whose own cookies pass 32 KiB cannot confirm links (stated with N3). |
| N5 | crate `a1_the_link_reservation_binds_the_nonce_only_when_cookie_and_form_match` (extended), `n5_the_confirm_cookie_lives_as_long_as_its_challenge` | `OPEN_CONFIRM` returns `expires_at`; `set_cookie(expires_at)` lives to it, at most 1 hour. | — |
| Notes | — | F4, F7b, F8 wording (README, `access`, `refresh` docs); F9 codes E0451, E0308, E0382, E0599; L1 and N3 in "Risks you accept"; the reviewers' five payment additions. | F9: stable rustdoc does not compare the codes; each was verified with `RUSTC_BOOTSTRAP=1 cargo test --doc` (a wrong code fails there). |

### Contract changes

In the `CHANGELOG.md` files. `subscription-payments`: `parse_subscription_from_own_stripe_call(status, raw, ..)`, `decide_refresh(&pending, status, raw, ..)`, `Error::ProviderAnswer`; `written_at` column (schema changed), `StoredSubscription::written_at`, `PAST_DUE_RECHECK_SECONDS`, `SELECT_USER_SUBSCRIPTIONS` returns `written_at`. `topup-payments`: `topup_disputes.operator_closed` (schema changed), `UPSERT_DISPUTE`, `RESOLVE_DISPUTE`, `SELECT_REVIEW`. `passwordless-auth`: `IssuedChallenge::decide` replaces `SendLimits::decide`; `MAX_CONFIRM_FORM_BYTES`, `MAX_COOKIE_HEADER_BYTES`; `from_post` refusals; `OPEN_CONFIRM` returns `expires_at`; `OpenConfirm::set_cookie(expires_at)`. `payments-sqlite`: `fetch` returns `Option<(u16, Vec<u8>)>`. `passwordless-sqlite`: `confirm_page` reads `expires_at`.

### Tests changed with the contract

- Every `payments-sqlite` fetch closure returns `(200, body)`; parser calls pass 200.
- `m1_the_link_only_policy_drops_the_code_even_on_a_row_with_code` → `m1_the_link_only_policy_acts_in_the_batch_and_decide_follows_its_row`: `decide` has no policy any more; the test checks that `LinkOnly` binds 0 for `?11`/`?13` and that `[0]` mails the link only.
- `l3_a_cookie_header_filled_from_the_form_binds_nothing` → `l3_a_urlencoded_form_or_a_bare_nonce_as_the_cookie_header_binds_nothing` (N1: the old name claimed too much; same assertions).
- `p_m2_a_failure_on_day_25_keeps_access_for_the_whole_window`, `r_m3_past_due_access_ends_with_the_grace_window`, `r_m3_a_failed_payment_after_the_trial_starts_the_window_when_it_is_stored`: outside the window a row last written more than a day ago is `RefreshFirst`, not `Denied` (F2); the `Denied` after a refresh is in `tests/lost_recovery.rs`.
- Fixtures: `StoredSubscription` literals gained `written_at`; the prune fixture inserts it; `set_cookie` calls pass an `expires_at`. No test was removed.

### Gates

`cargo fmt --check`; clippy native all features and wasm32 (`-D warnings`); `cargo test --workspace --all-features`: 249 passed, 0 failed (226 before); `cargo audit` exit 0; `cargo deny check` ok. No changed file over 300 lines (the sign-in bounds moved to `crates/passwordless-auth/docs/bounds.md`).

Incident: commit `bf7db62` emptied `crates/passwordless-auth/README.md` by mistake (a script truncated it); `a3a1895` restores it from `bf7db62^` with the L2 text.

