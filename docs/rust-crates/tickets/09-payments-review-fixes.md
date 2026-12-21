---
type: Ticket
title: "09 — Fix the security review findings in the Stripe crates"
description: Close findings H1, H2, M1–M4, L1–L6 and the notes of the payments security review, and add a reference D1/SQLite adapter.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["04"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:17:39+09:00" }
---

# 09 — Fix the security review findings in the Stripe crates

Part of [the map](../map.md). Source: [the review](../reviews/04-payments.md). Each finding has a reproduction or reasoning there; first turn each one into a failing test, then fix. No application uses these crates from this repository yet, so the API may change.

## Scope

- **H1 — exactly-once credit depends on host code.** Make the safe path the only path, as in `passwordless-auth`: the crate provides the schema and the exact SQL (statement builders, no storage trait) for "record receipt + mark purchase paid + credit" as ONE atomic unit that works on D1 (a single batch; no interactive transaction) and on SQLite/Postgres. The guard is on the purchase row (`UPDATE … WHERE id = ? AND fulfilled_at IS NULL … RETURNING`), not only on the receipt id, so a retry, a second event type for the same payment and an API lookup all credit at most once. Add an example crate on real SQLite that proves it with concurrent deliveries, like `examples/passwordless-sqlite`.
- **H2 — the subscription verifier needs trusted facts before it verifies.** Split it: (1) verify the signature and parse to a typed, verified event that carries the customer, subscription, price and ownership marker; (2) the host loads its own row by those verified ids; (3) a pure decision compares the event with the row. Events of another application on a shared account, unknown event types and unknown prices return a typed "ignore, answer 2xx" outcome, never a hard error. Errors say whether Stripe should retry (N5).
- **M1 — refund before completion.** A refund or dispute for a purchase that is not yet fulfilled must mark it so that a later completion does not credit.
- **M2 — strict parsing of `charge.refunded` before matching.** Match first; an event that is not ours is ignored (2xx), not an error.
- **M3 — `decide_lifecycle` trusts a caller-built "fresh" fact.** The fresh-state type can be built only from a parsed Stripe API response (private constructor); document that the host must fetch the subscription after an event.
- **M4 — disputes and failed refunds.** Add typed facts for `charge.dispute.created`/`closed` and `refund.failed` so a host can reverse or restore credit.
- **L1** the lookup parser's output type cannot be used where a verified event is required. **L2** the stored-request check covers the ownership marker, quantity and return URLs, and `checkout_action` runs it. **L3** return URLs must be on the configured origin. **L4** idempotency keys include the application and the attempt. **L5** trial eligibility is checked per application user, and the history is filtered to the customer. **L6** a second active subscription keeps access when the first is canceled.
- **N1–N4.** A README and CHANGELOG for each of the three crates: the pinned Stripe API version and how to set it on the endpoint; one shared function for "which status grants access"; `Debug` does not print customer emails; one bad secret in the rotation list does not stop verification with the others.

## Done when

- [x] Each High and Medium finding has a test that failed before the fix and passes after it
- [x] The SQLite example proves exactly-once credit under concurrent and repeated deliveries, D1 style
- [x] All gates of the map pass on this branch (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [x] `## Outcome` written, with every API change listed

## Outcome

Branch `fix/rust-crates-payments-review`, commits `ce35674`, `1d4c58a`, `d35b22e`,
`0bba168` and this record. Every reproduction below was first run against the old
API (a throwaway test with the review's scenario) and failed as shown; the fix
commit carries the test in the new API.

### High and Medium

| Finding | Failing reproduction (old result) | Fix | Tests now | Residual risk |
| --- | --- | --- | --- | --- |
| H1 | `h1_one_payment_is_credited_at_most_once` (4 credits for one payment) | `topup_payments::sql`: one batch per event; guard on the purchase row (`granted_units` → view `topup_entitlements`, ledger key `(purchase_id, seq)`); `decide`/`AtomicStore` removed | `payments-sqlite` `h1_a_stripe_retry_credits_once`, `h1_two_event_types_and_a_lookup_for_one_payment_credit_once_in_every_order` (90 interleavings), `h1_an_api_lookup_racing_the_webhook_and_its_retries_credits_once` (6 connections), `h1_a_pending_then_paid_payment_credits_once_and_paid_never_moves_back` (24 orders) | Holds only if the host runs each batch as ONE unit. SQL tested on SQLite only; PostgreSQL untested (`$N` parameters). Spending credits is host-owned. |
| H2 | `h2_foreign_or_changed_price_events_are_not_hard_errors` (`InvalidProviderFact`) | `verify_subscription_event` (signature + marker, no host input); `decide_lifecycle` with `CustomerBinding`, `known_prices`; typed `Ignore`/`Review`/`Apply`; `Error::answer` | `review_fixes::h2_foreign_or_changed_price_events_are_not_hard_errors`, `payments-sqlite` `h2_l6_the_endpoint_answers_and_a_second_subscription_keeps_access` | One Stripe API call per event. A non-terminal move to an unknown price keeps the old row until `access` asks for a refresh. Subscriptions without the marker are ignored. |
| M1 | `m1_refund_before_completion_blocks_credit` (`Reject(Payment)`, then `Credit`) | Refunds and disputes stored by PaymentIntent (`topup_charges`, `topup_disputes`) before any purchase binds it; the entitlement reads them | `m1_a_refund_before_the_completion_withholds_the_credit_in_every_order` (180 interleavings), `m1_the_refund_first_order_is_stored_by_payment_and_read_at_completion` | Rows for other applications' payments accumulate in `topup_charges`; no prune statement yet. |
| M2 | `m2_foreign_charge_refunds_are_not_errors` (`Err(Identity)`) | Charge facts read `payment_intent` first; none or another marker → `Ignored`; odd shape → `ChargeChange::Unsupported` | `review_fixes::m2_foreign_or_unsupported_charge_refunds_are_not_errors`, `payments-sqlite` `m2_an_unsupported_charge_of_our_payment_withholds_credit_and_flags_review` | An unsupported fact for our own payment withholds the whole credit until an operator looks. |
| M3 | `m3_event_snapshot_cannot_restore_access_after_cancel` (status `Active` after cancel) | `FetchedSubscription` (private, only from `parse_subscription_response`); `SubscriptionFact` fields private; guarded upsert, terminal final | doctest `FetchedSubscription` (compile_fail), `review_fixes::m3_only_a_lookup_of_the_same_subscription_is_a_fresh_state`, `payments-sqlite` `m3_a_stale_fetch_cannot_restore_access_after_cancel_in_any_order` | This proof found a second bug, fixed in `1d4c58a`: a skewed-clock stale fetch blocked the later cancel; a terminal status now always applies. Two non-terminal fetches in one second: last writer wins until the next event. |
| M4 | `m4_disputes_are_facts` (`Ignored`) | `ChargeChange::{Dispute, RefundFailed}`; open/lost dispute → 0 units, won/inquiry closed → restored, closed is final; failed refund → review notice | `review_fixes::m4_disputes_and_failed_refunds_are_typed_facts`, `m4_an_open_dispute_withdraws_the_credit_and_a_won_dispute_restores_it`, `m4_a_lost_dispute_keeps_the_credit_withdrawn_in_every_order`, `m4_a_failed_refund_is_a_notice_and_never_restores_credit_by_itself` | A failed refund never restores credit by itself (operator decides). An unknown dispute status counts as open. |

The SQLite proof also found a third bug before it was committed: the mismatch flag
used `NULL = 'cus_…'` and stayed silent; the customer comparison is now null-safe.

### Low and notes

- **L1** `SessionLookup` is a separate type, made only by `parse_session_response`
  as the answer to the host's own request; doctest (compile_fail) and
  `l1_a_lookup_must_answer_the_request_the_host_sent`.
- **L2** `checkout_request_matches` checks every written field and refuses unknown
  keys; `checkout_action` runs it (`l2_the_stored_request_check_covers_every_written_field`,
  `l2_a_row_that_differs_from_its_stored_request_is_never_sent`).
- **L3** Subscription return URLs are paths on a `ReturnOrigin`
  (`l3_return_urls_stay_on_the_configured_origin`).
- **L4** Keys are `{application}_{kind}_{attempt}` for top-ups, customers and
  Checkout; a new attempt with the old id is refused
  (`l4_idempotency_keys_name_the_application_and_the_attempt`,
  `l4_a_new_attempt_needs_a_new_key_and_keys_name_the_application`).
- **L5** History bound to the customer; `trial_used_by_user`; `trial_used` kept per
  row (`l5_history_is_bound_to_the_customer_and_the_trial_is_per_user`).
- **L6** One row per subscription; `access`, `duplicates`; the batch returns the live
  subscriptions (`l6_n4_a_second_subscription_keeps_access_when_the_first_ends`).
- **N1** Pinned versions and the endpoint setting are in each README.
- **N2** Redacted `Debug` (`n2_debug_prints_no_body_and_no_object`).
- **N3** A bad secret is skipped; `check_secrets`
  (`n3_one_bad_secret_does_not_stop_rotation_and_errors_say_how_to_answer`).
- **N4** READMEs and CHANGELOGs; `Status::grants_access` is the one rule (it
  includes `past_due`: an owner decision may change that).
- **N5** `Answer` and `Error::answer()` in all three crates
  (`n5_errors_say_whether_stripe_should_retry`).
- Added beyond the review: `SELECT_RECEIPT_REVIEW` lists an owned paid session whose
  purchase row is missing (money taken, nothing to credit).

### API changes

All are listed in the three `CHANGELOG.md` files. In short: `stripe-protocol` —
`TopupFact::Charge`/`Ignored(reason)`, `SessionLookup`/`parse_session_response`
(replaces `parse_authenticated_topup_lookup`), `Answer`, `check_secrets`,
`idempotency_key`, `ReturnOrigin::url`, `sql::{Statement, Value}`, no
`Checkout::idempotency_key`, stricter `Ownership`, wider `ExpectedCheckoutRequest`.
`topup-payments` — `sql` module, `credit_units`, `TopupConfig` argument of
`checkout_action`; `decide`, `AtomicStore` and their types removed.
`subscription-payments` — `verify_subscription_event`, `FetchedSubscription`,
`decide_lifecycle(event, binding, fresh, known_prices, now)`, `sql` module,
`access`; `verify_lifecycle_event`, `ExpectedSubscription`, `CurrentState` and the
replacement types removed; request inputs take `ownership`, origin and paths.

### Tests changed because the API changed

- `stripe-protocol`: `request_has_one_explicit_version_and_local_http_requires_opt_in`
  and `ownership_cannot_overwrite_purchase_identity_but_consumer_markers_work`
  (no `idempotency_key` input); `subscription_variant_cannot_widen_topup_parsing`
  (the lookup parser takes the request; the version is on the request);
  `foreign_is_inert_but_malformed_owned_fact_fails` (`Ignored(_)`).
- `topup-payments`: `durable_identity_and_request_are_ready_before_send` (derived
  key, `credit_units`), `lost_response_reuses_exact_request_then_requires_reconciliation`
  (`TopupConfig`). Moved to `examples/payments-sqlite/src/tests/binding.rs` with the
  same names, now on the SQL: `customer_binding_is_explicit_for_both_consumers`,
  `mismatched_verified_facts_never_credit_and_paid_never_moves_backwards`,
  `public_adapter_seam_is_one_atomic_call_with_application_grant` (a failing batch
  writes nothing).
- `subscription-payments`: `dahlia_parser_requires_item_level_period_and_exact_owned_configuration`
  (customer, user, mode, price mismatches are now refused by the decision, quantity
  by the parser); `signed_lifecycle_kinds_are_recognized_and_unknown_is_inert`;
  `lifecycle_rejects_bad_signature_identity_time_and_owned_data` (`Signature`
  instead of `InvalidEvent`; a missing user is refused by the fresh parse);
  `lifecycle_uses_current_provider_state_not_event_time` (reads the batch);
  `all_retained_statuses_and_scheduled_cancellation_are_lifecycle_facts` (getters);
  the three checkout tests and three request tests (customer-bound history, local
  rows, `trial_used_by_user`, `Recover { .. }`, attempt ids, origin and paths).
  `replacement_rules_preserve_current_and_allow_equal_nonterminal_restore` moved to
  `payments-sqlite` (per-subscription rows replace the current pointer).
- Removed examples: `topup-payments/examples/sqlite_fixture_generator` and
  `subscription-payments/examples/subscription_decision_driver` fed adapters that
  are not in this repository; `payments-sqlite` replaces both.

### Gates

`cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D
warnings`, `cargo clippy -p stripe-protocol -p topup-payments -p
subscription-payments --lib --target wasm32-unknown-unknown -- -D warnings`, `cargo
test --workspace --all-features` (131 tests; payment crates and example 24 → 58),
`cargo audit` (no advisory), `cargo deny check` (advisories, bans, licences,
sources ok): all pass. No file over 300 lines; docs on every public item.

### Left for later

- A prune statement for old receipts and for charge rows of other applications.
- A parser for the customer-creation answer (the host reads `id` itself).
- A PostgreSQL run of the SQL.
- Owner decision: whether `past_due` grants access.

