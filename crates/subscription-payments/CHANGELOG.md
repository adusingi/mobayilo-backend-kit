---
type: Changelog
title: subscription-payments changelog
description: Changes of the subscription-payments crate, newest first.
tags: [rust, payments, stripe, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

### Documentation

- In a Cloudflare Worker, the new crate `worker-host` does the connections, so the README points to
  it and not to an adapter to copy. No code change.

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

No change; the version follows the workspace.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

## 0.3.1 — 2026-12-22

No change; the version follows the workspace.

## 0.3.0 — 2026-12-22

No change; the version follows the workspace.

## 0.2.0 — 2026-12-22

No change; the same code as 0.1.0, released with the workspace.

## 0.1.0 — 2026-12-22

First release. Supported databases: Cloudflare D1 and SQLite.

### Ticket 14 (final reviews)

- An error answer of Stripe is a failure, never a hold (F1):
  `parse_subscription_from_own_stripe_call(status, raw, &pending, ownership)` and
  `decide_refresh(&pending, status, raw, ownership, known_prices, now)` take the
  HTTP status. A status other than 2xx, or a body whose `object` is not
  `subscription`, is the new `Error::ProviderAnswer` (`answer()` is `Retry`);
  nothing is written. `HoldReason::Unreadable` is only a 2xx subscription.
- A lost recovery is found (F2): new column `written_at` (the database clock of
  the row's last write; `sql::SCHEMA` changed, `SELECT_USER_SUBSCRIPTIONS` returns
  it), field `StoredSubscription::written_at` (0 from a fact), constant
  `PAST_DUE_RECHECK_SECONDS` (one day). `access` answers `RefreshFirst` for a
  `past_due` row that its window does not grant when the last write is more than
  that old (also with `PastDuePolicy::Deny`), else `Denied` as before.
- Docs: `access` compares `now` (the wall clock) with database times; the clock
  difference moves the window by that much (F8). A failed refresh writes nothing
  and the host throttles it (F7b).
- README: "the types allow no other order" holds with the crate's own request
  (F4); "Risks you accept" names the held unsettled row that grants, the lost
  recovery, failed refreshes and the two clocks.
- The `compile_fail` doctests name their error codes (`E0451`, `E0308`, F9).

### Ticket 13 (third-round review)

The contract is frozen for the first release. No release exists yet: drop and
recreate every table made by an earlier contract (`sql::SCHEMA` changed). From the
first release on, every schema change comes with a numbered migration.

- `past_due_since` is the database clock of the write that first stores
  `past_due`; it stays through every state that does not pay and only a stored
  `active` or `trialing` clears it (P-M2). `StoredSubscription::from(&fact)` sets
  it to `None`.
- The revision is opaque (P-L1): `sql::select_customer` returns
  `Result<CustomerQuery, Error>`; `CustomerQuery::binding(column)` reads its row
  into `CustomerBinding` (no lifetime, private fields, getters, with
  `subscription_id`). `SELECT_CUSTOMER` returns `subscription_id`.
  `subscription_lookup_request(binding) -> PendingLookup`;
  `parse_subscription_from_own_stripe_call(raw, &pending, ownership)`;
  `FetchedSubscription::binding`; `decide_lifecycle(&event, &fresh, known_prices,
  now)` (no binding argument; `UnknownCustomer` is the host's answer when the
  customer has no row).
- Refreshes always end (P-L2): `decide_refresh(&pending, raw, ownership,
  known_prices, now) -> RefreshOutcome::{Apply, Hold(HoldReason, batch)}`. Column
  `held`; `sql::{HOLD_SUBSCRIPTION, SELECT_SETTLEMENT, SELECT_HELD_SUBSCRIPTIONS}`;
  `StoredSubscription::held`; `SELECT_USER_SUBSCRIPTIONS` returns `held`; `access`
  judges a held row by its stored state and never answers `RefreshFirst` for it.
  Every `SubscriptionBatch` is: the write, `SELECT_SETTLEMENT` (`unsettled`,
  `held`), `SELECT_LIVE_SUBSCRIPTIONS`. Every upsert clears `held`.
- A terminal subscription without items is applied: its period is `ended_at`,
  `canceled_at` or `created`, its price is empty, and the upsert keeps the stored
  price.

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
