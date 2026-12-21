---
type: Ticket
title: "13 — Stripe crates hardening after the third review"
description: Close findings P-M1, P-M2, P-L1–P-L3 and the notes of the third-round payments review, then freeze the contract for the first release.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["11"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T06:59:28+09:00" }
---

# 13 — Stripe crates hardening after the third review

Part of [the map](../map.md). Source: [the third-round review](../reviews/11-payments-recheck-2.md). Test first. This is the last fix round before the owner's acceptance: after it, the remaining risks are stated in the READMEs, not fixed.

## Decisions (CTO, for the owner, 2026-12-22 — the owner can change them)

- **The `past_due` grace window starts when the database first stores the `past_due` state**, at the database clock, and stays fixed while the state stays `past_due`. It is cleared only when Stripe reports a paying state. Reason: Stripe gives no "failed since" field; the period start cuts off a customer who fails in the middle of a period. This start can be later than the real failure by the delivery delay, never earlier, so a customer is never cut early, and access is bounded by the policy plus that delay.
- **Money records are never pruned while they can still change a credit.** A refund or dispute that is not bound to a purchase is kept. Reason: a lost refund is a money loss; the storage cost is small.

## Scope

- **P-M1 (Medium) — a pruned unbound refund gives full credit later.** Implement the decision; the lookup path must find a refund or dispute stored before the purchase was bound, whatever its age. Add the reviewer's scenario as a test (completion event never processed, refund stored, 30+ days pass, prune, lookup).
- **P-M2 (Medium) — the grace window starts at the period start.** Implement the decision. Tests: failure on day 25 of a period keeps access for the whole window; a state that was never stored does not move the window; paying and failing again starts a new window only after a stored paying state; plan change, pause and resume do not restart the window while the state stays `past_due`.
- **P-L1 — the revision is a free integer.** Make the safe path the only path: an opaque type that only `select_customer` output can produce, consumed by the upsert; a host cannot pass 0 or a value read after the fetch without writing visibly wrong code. Add a test for the review's two misuse cases.
- **P-L2 — an ignored refresh leaves the row unsettled forever.** An ignored refresh settles the row or reports `unsettled: true` truthfully, with a bounded number of Stripe calls.
- **P-L3 — `release_charge_hold` during an open dispute.** Disputes are stored; the release statement refuses while one is open.
- **Notes.** `Statement` `Debug` does not print bound values. A terminal status with an empty items list is applied. The ordering tests gain price change, cancel + reactivation, terminal states, and refreshes interleaved with deliveries. CHANGELOG states that tables from the earlier contract must be recreated (no release exists yet).
- Update READMEs (add "Risks you accept" in plain words, from the review's list), CHANGELOGs and `examples/payments-sqlite`. Mark the contract frozen for the first release.

## Done when

- [x] P-M1, P-M2, P-L1, P-L2, P-L3 each have a test that failed before the fix and passes after it
- [x] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] Each README has a "Risks you accept" section
- [x] `## Outcome` written with every contract change

## Outcome

Branch `fix/rust-crates-payments-hardening`, commits `8a7a4c2` to the docs commit
of this record. For each finding the test was written first and failed on the old
code; P-L1's tests use the new types, so on the old code they do not compile (the
review's `t4` and `t5` showed the harm there).

| Finding | Test (old result) | Fix | Residual risk |
| --- | --- | --- | --- |
| P-M1 | `payments-sqlite` `p_m1_an_unbound_refund_survives_prune_and_withholds_a_late_lookup` (old: refund pruned, full credit) | `sql::prune` deletes receipts only; refund, dispute and failed-refund rows are never pruned (Decision). | Rows of other applications on the account are kept for good (small). |
| P-M2 | `p_m2_a_failure_on_day_25_keeps_access_for_the_whole_window`, `p_m2_a_state_that_was_never_stored_does_not_move_the_window`, `p_m2_only_a_stored_paying_state_starts_a_new_window` (old: window at the period start; reset after `unpaid`) | `past_due_since` = database clock (`strftime('%s','now')`) of the write that first stores `past_due`; kept through every non-paying state; cleared only by a stored `active`/`trialing`. **Hole closed:** the old rule cleared the window when the status left `past_due` (for example to `unpaid`), so `past_due → unpaid → past_due` restarted it without a payment. | The start is later than the failure by the delivery delay (or until a refresh). A recovery that is never stored lets the next failure count from the first one. |
| P-L1 | `p_l1_a_read_after_the_fetch_cannot_settle_a_stale_state`, `p_l1_a_binding_comes_only_from_the_row_of_its_own_query`, `compile_fail` docs on `CustomerBinding` and `subscription_lookup_request` | `sql::select_customer → CustomerQuery`; only `CustomerQuery::binding(column)` (the row, checked against the query's customer and subscription, revision 0..2^53−1) makes the opaque `CustomerBinding`; `subscription_lookup_request(binding) → PendingLookup`; `FetchedSubscription` carries the binding to the upsert. | A host can still fabricate a row closure or parse a body against a request it did not send (visibly wrong code). |
| P-L2 | `p_l2_a_refresh_that_cannot_settle_holds_the_row_after_one_call`, `p_l2_an_interleaved_refresh_reports_the_row_unsettled` (old: `unsettled: false` reported, `RefreshFirst` forever), `p_l2_a_held_row_whose_period_ended_is_denied_without_more_calls` | `decide_refresh(&pending, raw, ..) → RefreshOutcome::{Apply, Hold(HoldReason, batch)}`; column `held`, `HOLD_SUBSCRIPTION` (only at the read revision); `access` judges a held row by its stored state, never `RefreshFirst`; every write clears `held`; every batch reads `unsettled, held` (`SELECT_SETTLEMENT`). At most one Stripe call per write of a row. | A held row with an ended period is denied until the next write or an operator (for example a price missing from `known_prices`). A cut-off body is `Err` (retry later, not in a loop). |
| P-L3 | `p_l3_a_release_during_an_unreadable_open_dispute_is_refused` (old: 100 units back, no dispute row), `p_l3_a_dispute_without_a_readable_id_is_stored_and_resolved_by_the_operator`, `stripe-protocol` `p_l3_an_unreadable_dispute_is_a_dispute_fact_with_its_id` | `ChargeChange::UnsupportedDispute`; stored as `open` (`unknown_<event id>` without an id); `RELEASE_CHARGE_HOLD` refuses while a dispute is open and returns a row when it released; `resolve_dispute` for the operator. | An unreadable dispute without an id needs an operator to close it. |

### Notes

- P-N1: `Statement` and `Value` `Debug` print no bound value (`p_n1_statement_debug_prints_no_bound_value`, failed before).
- Terminal status with empty items is applied (`p_n_a_terminal_subscription_without_items_is_applied`, failed before; `p_n_a_cancellation_without_items_ends_access_and_stays_final`).
- P-N4: `tests/ordering/gaps.rs`: price change (4,200 schedules), cancel + reactivation, a cancellation after a failure, refreshes interleaved with deliveries (1,500 sampled each). The harness now checks the stored price and `cancel_at_period_end` of a settled row.
- P-N2: the CHANGELOGs say to recreate tables of the earlier contract; numbered migrations from the first release on. READMEs have "Risks you accept" and "Contract" (frozen for the first release).

### Contract changes

In the three `CHANGELOG.md` files. `stripe-protocol`: `ChargeChange::UnsupportedDispute`; redacted `Debug`. `topup-payments`: removed `PRUNE_FOREIGN_*`; nullable dispute currency/amount; `UPSERT_DISPUTE` coalesces; `RELEASE_CHARGE_HOLD` guard and `RETURNING`; `RESOLVE_DISPUTE`, `DisputeReview`, `resolve_dispute`; `SELECT_HELD_PURCHASES.open_disputes`. `subscription-payments`: `CustomerQuery`, opaque `CustomerBinding` (no lifetime), `PendingLookup`, `subscription_lookup_request(binding)`, parser takes `&PendingLookup`, `FetchedSubscription::binding`, `decide_lifecycle` without a binding argument, `decide_refresh` new signature, `RefreshOutcome`, `HoldReason`, `held` column and field, `HOLD_SUBSCRIPTION`, `SELECT_SETTLEMENT`, `SELECT_HELD_SUBSCRIPTIONS`, batch order (write, settlement, live), `past_due_since` semantics, `StoredSubscription::from` gives `None`, terminal without items. `payments-sqlite`: `SubscriptionWebhook::{refresh, held}`; no fetch for an unknown customer; `unsettled` from the batch's read.

### Tests changed with the contract

- `r_n4_prune_keeps_purchases_ledgers_and_own_charges`: the foreign refund row now stays (2 rows, not 1).
- `r_m3_past_due_access_ends_with_the_grace_window` and `r_m3_a_failed_payment_after_the_trial_starts_the_window_when_it_is_stored` (renamed from `..._at_the_trial_end`): read the window start from the row, not the period start; the second gained a check of the window end.
- `dahlia_parser_requires_item_level_period_and_exact_owned_configuration`: the request's version can no longer be changed, so the `InvalidVersion` case became a check that the request pins the version.
- `h2_foreign_or_changed_price_events_are_not_hard_errors`: `UnknownCustomer` is the host's answer without a fetch; the test now checks that another customer's row is refused.
- Fixtures: `BINDING` → `binding`/`pending` built from a row; `decided` and `binding_at` build bindings from a row with the revision of the read; `StoredSubscription` literals gained `held`; the prune fixture inserts the `held` column; the shared `stored_subscriptions` helper replaced five copies. No test was removed.

### Gates

`cargo fmt --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `cargo clippy -p stripe-protocol -p topup-payments -p subscription-payments --lib --target wasm32-unknown-unknown -- -D warnings`; `cargo test --workspace --all-features` (208 including doc tests, 0 failed; payment crates and example 77 → 96: stripe-protocol 15 → 17, topup-payments 5, subscription-payments 24 → 25, payments-sqlite 33 → 49; subscription doc tests 1 → 3 `compile_fail`); `cargo audit` (no advisory); `cargo deny check` (ok). No file over 300 lines; docs on every public item.

