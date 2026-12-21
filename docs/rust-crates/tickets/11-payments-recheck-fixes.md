---
type: Ticket
title: "11 — Fix the second-round review findings in the Stripe crates"
description: Close findings R-M1, R-M2, R-M3, R-L1–R-L3 and the notes of the second-round payments review.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["09"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:30:42+09:00" }
---

# 11 — Fix the second-round review findings in the Stripe crates

Part of [the map](../map.md). Source: [the second-round review](../reviews/09-payments-recheck.md). Test first: each finding gets a test that fails before its fix.

## Decisions (CTO, for the owner, 2026-12-22 — the owner can change them)

- **`past_due` access.** A subscription in `past_due` keeps access only inside a grace window that starts at the first failed payment; the window is a host setting (`PastDuePolicy`: `Deny`, or `Grace { days }`), default 7 days. Never unlimited. Reason: unlimited access without payment is a money loss; an immediate cut punishes a customer whose card failed once.
- **Supported databases.** The SQL contract is for D1 and SQLite. PostgreSQL is not supported in this release; the READMEs say so plainly (R-N1) instead of implying it.

## Scope

- **R-M1 (Medium) — the same application's subscription Checkout gives a 5xx on the top-up endpoint.** Each crate recognises the other mode as "not mine" and returns the typed ignore outcome (2xx). Add a test with both crates receiving every event of a top-up and of a subscription signup: neither ever returns an error for the other's events. Consider one shared classification in `stripe-protocol`.
- **R-M2 (Medium) — non-final subscription states are ordered by host time.** Order by facts from Stripe, not by the host clock: record the time before nothing; use the event's `created` and the fetched object's own fields to decide which state is newer, and when order cannot be decided return `RefreshFirst` instead of `Denied`. A stale `incomplete` can never replace `active`; a newer `unpaid` can never lose to an older `active`. Extend the interleaving tests so fetched states are not fixed in advance (slow fetches, out-of-order answers).
- **R-M3 (Medium) — `past_due` grants access with no limit.** Implement the decision above.
- **R-L1** document precisely what the "own Stripe answer" types can and cannot prove, and make the host-facing function names say it (the bytes must come from the host's own HTTPS call to Stripe). **R-L2** add the statement that clears an "unsupported" hold after an operator decision, and the query that lists held purchases. **R-L3** a cancellation or deletion event is honoured even when the subscription has an unsupported shape.
- **Notes.** R-N2: the SQL contract documents and the example checks that amounts stay inside the 53-bit range. R-N3: `CustomerRequest` `Debug` does not print the email. R-N4: prune statements for receipts, foreign charge rows and old subscription rows. R-N6: the idempotency-key edge cases named in the review.
- Update READMEs, CHANGELOGs and `examples/payments-sqlite`.

## Done when

- [x] R-M1, R-M2, R-M3 each have a test that failed before the fix and passes after it
- [x] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] `## Outcome` written with every API change

## Outcome

Branch `fix/rust-crates-payments-review`, commits `9511ffc` to `6c98f3d` and this
record. For each Medium the test was written first, run against the old code
(it failed as shown), and committed with its fix.

### Medium

| Finding | Test (old result) | Fix | Residual risk |
| --- | --- | --- | --- |
| R-M1 | `payments-sqlite` `r_m1_both_endpoints_accept_every_event_of_the_other_product`: 14 events of a subscription signup and a top-up, sent to both endpoints, each in its own API version (old: `Retry` for the subscription Checkout on the top-up endpoint); `stripe-protocol` `r_m1_an_owned_session_that_is_not_a_topup_is_ignored` | `Ignored::NotTopup`: an owned session with another mode or no `metadata[purchase_id]` is ignored (2xx). One marker may serve both crates (documented). | An owned top-up session of mode `payment` that cannot be read still answers 5xx (our own fault, by design). |
| R-M2 | `payments-sqlite` `tests/ordering.rs`: Stripe changes, delivery reads, fetches (answered late, reading Stripe's state when they run) and batches in every order, with host clocks that run backwards. `r_m2_a_stale_incomplete_never_denies_a_paying_customer`, `r_m2_a_newer_unpaid_never_loses_to_an_older_active`, `r_m2_a_payment_after_unpaid_restores_access_in_every_order` (4,200 schedules each; old: `Denied` for a payer, `Granted` after `unpaid`); new `r_m2_renewals_failures_and_recovery_over_two_periods` (1,500 random schedules, fixed seed) | Each row has `revision`; the host reads it with the customer row BEFORE the fetch. An unchanged revision at the batch proves the fetch is the newest (every committed state was fetched before its commit, so before the read). Otherwise Stripe's facts decide: terminal is final, nothing returns to `incomplete`, `current_period_start` only moves forward. If none decides, the stored state is kept and `unsettled = 1`; `access` answers `RefreshFirst`; `decide_refresh` settles it. Proven in the tests: a settled row is always Stripe's final state, and one lone refresh always settles. | Leaving `incomplete` decides every schedule; for two states in one period, 658 of 4,200 schedules end `unsettled` and need a refresh (a Stripe call at the next access, or right after the batch). The proof needs the host to read the revision before the fetch (documented; the reference handler does it). A Stripe API read that is itself stale is not modelled. |
| R-M3 | `payments-sqlite` `r_m3_past_due_access_ends_with_the_grace_window` ("leave past-due": old `Granted` three months after the failed payment); `r_m3_a_failed_payment_after_the_trial_starts_the_window_at_the_trial_end`; `subscription-payments` `r_m3_past_due_grants_only_inside_the_owner_window` | `access(rows, now, grace, PastDuePolicy)`; `PastDuePolicy::{Deny, Grace { days }}`, default 7 days, at most 31 (`MAX_PAST_DUE_GRACE_DAYS`). The window starts at `past_due_since` = `current_period_start` of the first `past_due` state, kept while the status stays `past_due`. | The window starts at the period start of the failed renewal, not at the exact failure time (at most about an hour earlier: never longer access). |

### Low and notes

- **R-L1** Renamed to `parse_session_from_own_stripe_call`,
  `parse_subscription_from_own_stripe_call`,
  `parse_subscription_page_from_own_stripe_call`; their docs, `SessionLookup`,
  `FetchedSubscription` and the READMEs say exactly what they prove and that a
  pure parser cannot prove where the bytes came from. `Request` fields stay public.
- **R-L2** `SELECT_HELD_PURCHASES`, `RELEASE_CHARGE_HOLD`, `ChargeReview`,
  `release_charge_hold` (one batch with the settle statements;
  `r_l2_an_operator_releases_a_held_credit_and_the_hold_is_listed`).
- **R-L3** A terminal status is read from its first item whatever the shape
  (`r_l3_a_cancellation_applies_whatever_the_item_shape`,
  `r_l3_a_cancellation_with_two_items_ends_access`).
- **R-N1** READMEs and the SQL module docs: D1 and SQLite are supported,
  PostgreSQL is not in this release (with the reasons).
- **R-N2** `sql::MAX_SAFE_INTEGER`, `Statement::safe_for_d1`; the reference
  adapter refuses an unsafe statement; the D1 sketch checks it
  (`r_n2_statements_say_whether_d1_binds_their_integers_exactly`,
  `r_n2_the_adapter_refuses_an_integer_that_d1_would_round`).
- **R-N3** `CustomerRequest` `Debug` prints the email length only
  (`r_n3_customer_request_debug_prints_no_email`).
- **R-N4** `topup_payments::sql::prune` (receipts not under review; refund,
  dispute and failed-refund rows of payments no purchase holds) and
  `subscription_payments::sql::prune_subscriptions` (ended rows without a trial);
  both refuse an age under 30 days (three `r_n4_*` tests).
- **R-N5** README step "Monitor": alert on the rate of `Retry` answers.
- **R-N6** `CustomerRequest::attempt`: key
  `{application}_customer_{user_id}_{attempt}`, next number only after Stripe
  refused the request; Checkout attempt ids are documented as never repeating
  (`r_n6_a_refused_customer_request_can_be_corrected_under_a_new_key`).
- From the review's walk-through: `SELECT_REVIEW` lists a purchase whose ledger
  sum differs from `granted_units` (a split batch;
  `a_split_batch_that_lost_a_credit_is_listed_for_review`).

### API changes

All are in the three `CHANGELOG.md` files. `stripe-protocol`: `Ignored::NotTopup`;
`parse_session_response` → `parse_session_from_own_stripe_call`;
`sql::MAX_SAFE_INTEGER`, `Statement::safe_for_d1`. `topup-payments`:
`sql::{SELECT_HELD_PURCHASES, RELEASE_CHARGE_HOLD, ChargeReview,
release_charge_hold, prune, PRUNE_*}`. `subscription-payments`: schema columns
`current_period_start`, `revision`, `unsettled`, `past_due_since`;
`UPSERT_SUBSCRIPTION` (`?8`, `?13`, returns `status, unsettled`);
`select_customer(customer_id, subscription_id)` returns `revision`;
`CustomerBinding::revision`; `decide_refresh`;
`SubscriptionFact::current_period_start` (required on the item);
`StoredSubscription::{customer_id, unsettled, past_due_since}`;
`access(.., PastDuePolicy)`, `PastDuePolicy`, `MAX_PAST_DUE_GRACE_DAYS`;
`Status::grants_access` without `past_due`; renamed parsers;
`CustomerRequest::attempt` and its redacted `Debug`;
`sql::{PRUNE_SUBSCRIPTIONS, prune_subscriptions, PRUNE_MIN_AGE_SECONDS}`.
`payments-sqlite`: `refresh_subscription`, `SubscriptionWebhook::unsettled`; the
handler reads the revision before the fetch; `run`/`run_batch` refuse unsafe
integers.

### Tests changed because the API changed

- Renamed parser calls in `stripe-protocol` `public_contract`, `review_fixes`;
  `subscription-payments` `main.rs`, `lifecycle.rs`, `review_fixes.rs`;
  `payments-sqlite` `tests.rs`, `exactly_once.rs`, `subscriptions.rs`.
- Fixtures gained `current_period_start` on the item (required now):
  `subscription-payments` `main.rs::subscription`, `payments-sqlite`
  `subscriptions.rs::subscription`.
- `CustomerBinding` literals gained `revision`; `StoredSubscription` literals
  gained `customer_id`, `unsettled`, `past_due_since`; `access` calls gained
  `PastDuePolicy::default()`; `CustomerRequest` literals gained `attempt: 1`.
- `payments-sqlite` `subscriptions.rs::decided` takes the revision read before
  the fetch; `m3_a_stale_fetch_cannot_restore_access_after_cancel_in_any_order`
  keeps its three skewed clocks (now audit only) with revision 0, and
  `replacement_rules_preserve_current_and_allow_equal_nonterminal_restore`
  passes the revision each write left.
- `subscription-payments` `l6_n4_a_second_subscription_keeps_access_when_the_first_ends`:
  the assertion `Status::PastDue.grants_access()` is now its negation (owner
  decision of this ticket). No test was removed.

### Gates

`cargo fmt --check`; `cargo clippy --workspace --all-targets --all-features -- -D
warnings`; `cargo clippy -p stripe-protocol -p topup-payments -p
subscription-payments --lib --target wasm32-unknown-unknown -- -D warnings`; `cargo
test --workspace --all-features` (152 tests, 0 failed; payment crates and example
58 → 79: 16 + 5 + 25 + 33); `cargo audit` (no advisory); `cargo deny check`
(advisories, bans, licences, sources ok): all pass. No file over 300 lines; docs
on every public item.

### Left for later

- A parser for the customer-creation answer; a signal when `insert_customer`
  failed after Stripe made the customer (events then give `UnknownCustomer`).
- An opaque response type built only in the host's transport (R-L1's stronger
  option); a PostgreSQL contract.

