---
type: Changelog
title: subscription-payments changelog
description: Changes of the subscription-payments crate, newest first.
tags: [rust, payments, stripe, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:15:32+09:00" }
---

# Changelog

## Unreleased

Fixes of the payments security review (ticket 09). No application used the crate,
so the API changed without a deprecation period.

### Added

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

### Changed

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

### Removed

- `verify_lifecycle_event`, `ExpectedSubscription`,
  `parse_authenticated_subscription`, `CurrentState`, `LifecycleDecision`,
  `LifecycleEffect`, `LifecycleReason`, `Receipt`, `Error::MissingCurrentSubscription`.
- The `subscription_decision_driver` example (it fed a harness outside this
  repository); `examples/payments-sqlite` runs the handler instead.
