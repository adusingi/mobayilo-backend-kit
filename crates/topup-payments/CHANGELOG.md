---
type: Changelog
title: topup-payments changelog
description: Changes of the topup-payments crate, newest first.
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

`sql::SCHEMA` changed (drop and recreate the tables; no release exists yet).

- Stripe's readable dispute result wins over an operator's close (F5): column
  `topup_disputes.operator_closed`; `RESOLVE_DISPUTE` sets it; `UPSERT_DISPUTE`
  moves an operator-closed dispute to the status of the next readable event (one
  with a currency) and clears the mark. An unreadable event changes nothing.
- `SELECT_REVIEW` lists purchases with an open or lost dispute, as its doc said
  (F6); a dispute stored before the purchase was bound is now visible.

### Ticket 13 (third-round review)

The contract is frozen for the first release. No release exists yet: drop and
recreate every table made by an earlier contract (`sql::SCHEMA` changed). From the
first release on, every schema change comes with a numbered migration.

- `sql::prune` deletes receipts only. Removed `PRUNE_FOREIGN_CHARGES`,
  `PRUNE_FOREIGN_DISPUTES` and `PRUNE_FOREIGN_REFUND_FAILURES`: a refund stored
  before its purchase is bound is never pruned (P-M1).
- `topup_disputes.currency` and `amount_minor` may be NULL; an unreadable dispute
  is stored as `open` (named `unknown_<event id>` without an id). `UPSERT_DISPUTE`
  fills in a missing currency and amount (P-L3).
- `RELEASE_CHARGE_HOLD` refuses while a dispute of the payment is open and returns
  `payment_id` when it released. Added `sql::RESOLVE_DISPUTE`, `sql::DisputeReview`
  and `sql::resolve_dispute`. `SELECT_HELD_PURCHASES` returns `open_disputes` (P-L3).

### Ticket 11 (second-round review)

- This application's subscription Checkout is `Plan::Ignore(Ignored::NotTopup)`
  (through `stripe-protocol`, R-M1).
- Added `sql::SELECT_HELD_PURCHASES`, `sql::RELEASE_CHARGE_HOLD`,
  `sql::ChargeReview` and `sql::release_charge_hold`: an operator releases a
  credit held by an unsupported refund or dispute shape (R-L2).
- Added `sql::prune` with `PRUNE_RECEIPTS`, `PRUNE_FOREIGN_CHARGES`,
  `PRUNE_FOREIGN_DISPUTES`, `PRUNE_FOREIGN_REFUND_FAILURES` and
  `PRUNE_MIN_AGE_SECONDS` (30 days) (R-N4).
- `sql::SELECT_REVIEW` also lists a purchase whose ledger sum differs from
  `granted_units` (a split batch lost a credit).
- Docs: D1 and SQLite are supported; PostgreSQL is not in this release (R-N1).

### Ticket 09

Fixes of the payments security review (ticket 09). No application used the crate,
so the API changed without a deprecation period.

#### Added

- `sql`: the D1 and SQLite storage contract — `SCHEMA` (tables, the
  `topup_entitlements` view), the statements as constants, `plan_event`,
  `plan_lookup`, `Plan`, `Batch`, `insert_purchase`, `select_balance`,
  `SELECT_REVIEW`, `SELECT_RECEIPT_REVIEW` (findings H1, M1, M4).
- `PurchaseRecord::credit_units` and `PreparePurchase::credit_units`: the units the
  purchase grants, fixed in the row so that the SQL grants from the row.
- `TopupConfig { ownership, origin }`, an argument of `checkout_action` (L2).
- `Error::answer()` and the re-export of `Answer`.

#### Changed

- `checkout_action(purchase, now, config)` re-checks every field of the stored
  request against the row and the configuration (L2).
- `PreparePurchase` has no `idempotency_key`: the key is
  `{application}_topup_{purchase_id}` (L4).
- A paid fact now wins over a failed or expired row (the money was collected); the
  credit is still given at most once.

#### Removed

- `decide`, `AtomicDecision`, `Effect`, `Mismatch`, `Receipt`, `RecordReason`,
  `EconomicClaim`, `AtomicStore`, `apply_atomically`, `ApplyError`: the SQL
  contract replaces the host-written store (H1).
- The `sqlite_fixture_generator` example (it fed an adapter outside this
  repository); `examples/payments-sqlite` replaces it.
