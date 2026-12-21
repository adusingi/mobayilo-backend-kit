---
type: Changelog
title: subscription-payments changelog
description: Changes of the subscription-payments crate, newest first.
tags: [rust, payments, stripe, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:27:11+09:00" }
---

# Changelog

## Unreleased

### Ticket 11 (second-round review)

Breaking (the crate is unreleased; `sql::SCHEMA` changed, so drop and recreate the
`subscriptions` table of a test database):

- Ordering by facts, not by host time (R-M2): `subscriptions` has
  `current_period_start`, `revision`, `unsettled` and `past_due_since`;
  `UPSERT_SUBSCRIPTION` takes `?8` period start and `?13` the revision read
  before the fetch, and returns `status, unsettled`. `sql::select_customer`
  takes the subscription id too and returns `revision`. `CustomerBinding` has
  `revision`. Added `decide_refresh` for a fetch without an event.
  `SubscriptionFact::current_period_start` (required on the item).
- `StoredSubscription` has `customer_id`, `unsettled` and `past_due_since`;
  `SELECT_USER_SUBSCRIPTIONS` returns them. An unsettled row makes `access`
  answer `RefreshFirst`.
- `past_due` (R-M3): `access(rows, now, grace, PastDuePolicy)`; added
  `PastDuePolicy::{Deny, Grace { days }}` (default 7 days) and
  `MAX_PAST_DUE_GRACE_DAYS` (31). `Status::grants_access` no longer includes
  `past_due`.
- Renamed `parse_subscription_response` and `parse_subscription_page` to
  `parse_subscription_from_own_stripe_call` and
  `parse_subscription_page_from_own_stripe_call` (R-L1).
- A terminal status is read whatever the item shape (R-L3).
- `CustomerRequest` has `attempt` (key `{application}_customer_{user_id}_{attempt}`)
  and a `Debug` without the email (R-N3, R-N6).
- Added `sql::PRUNE_SUBSCRIPTIONS`, `sql::prune_subscriptions` and
  `sql::PRUNE_MIN_AGE_SECONDS` (R-N4).
- Docs: D1 and SQLite are supported; PostgreSQL is not in this release (R-N1).

### Ticket 09

Fixes of the payments security review (ticket 09). No application used the crate,
so the API changed without a deprecation period.

#### Added

- `verify_subscription_event(raw, header, secrets, now, ownership)` returning
  `SubscriptionEvent::{Ignored(Ignored), Lifecycle(VerifiedLifecycleEvent)}` (H2).
- `FetchedSubscription`, `subscription_lookup_request`,
  `parse_subscription_response` (M3); `subscription_list_request`,
  `parse_subscription_page`, `SubscriptionPage`, `CompleteHistory::from_pages`.
- `CustomerBinding`, `LifecycleOutcome::{Ignore, Review, Apply}`,
  `LifecycleIgnore`, `Mismatch`.
- `sql`: `SCHEMA`, `INSERT_CUSTOMER`, `SELECT_CUSTOMER`, `UPSERT_SUBSCRIPTION`,
  `SELECT_LIVE_SUBSCRIPTIONS`, `SELECT_USER_SUBSCRIPTIONS`, `SubscriptionBatch` and
  builders.
- `StoredSubscription`, `access`, `Access`, `duplicates` (L6), `Status::grants_access`
  and `Status::parse` (N4).
- `Error::Signature`, `Error::Unsupported` and `Error::answer()` (N5).

#### Changed

- `decide_lifecycle(event, binding, fresh, known_prices, now)` returns a
  `LifecycleOutcome`; there is no "current subscription" pointer any more.
- `SubscriptionFact` fields are private, with getters; it has no `quantity`.
- `CustomerRequest`, `CheckoutRequest`: an `ownership` marker; `CheckoutRequest`
  takes `attempt_id` instead of `idempotency_key`, and `origin` plus
  `success_path`/`cancel_path` instead of URLs; `PortalRequest` takes `origin` and
  `return_path` (L3, L4). Checkout writes the marker to the session and to
  `subscription_data[metadata]`.
- `CompleteHistory::after_last_page` takes the customer id and refuses items of
  another customer (L5). `CheckoutPlan` takes `local: &[StoredSubscription]` and
  `trial_used_by_user`; `CheckoutAction::Recover` carries the id and status.
- `plan_checkout` refuses a new attempt with the id of the stored one (L4).
- `Error::InvalidEvent` no longer covers a bad signature (`Error::Signature`).

#### Removed

- `verify_lifecycle_event`, `ExpectedSubscription`,
  `parse_authenticated_subscription`, `CurrentState`, `LifecycleDecision`,
  `LifecycleEffect`, `LifecycleReason`, `Receipt`, `Error::MissingCurrentSubscription`.
- The `subscription_decision_driver` example (it fed a harness outside this
  repository); `examples/payments-sqlite` runs the handler instead.
