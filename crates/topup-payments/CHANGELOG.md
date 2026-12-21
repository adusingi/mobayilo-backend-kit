---
type: Changelog
title: topup-payments changelog
description: Changes of the topup-payments crate, newest first.
tags: [rust, payments, stripe, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:15:32+09:00" }
---

# Changelog

## Unreleased

Fixes of the payments security review (ticket 09). No application used the crate,
so the API changed without a deprecation period.

### Added

- `sql`: the D1 and SQLite storage contract — `SCHEMA` (tables, the
  `topup_entitlements` view), the statements as constants, `plan_event`,
  `plan_lookup`, `Plan`, `Batch`, `insert_purchase`, `select_balance`,
  `SELECT_REVIEW`, `SELECT_RECEIPT_REVIEW` (findings H1, M1, M4).
- `PurchaseRecord::credit_units` and `PreparePurchase::credit_units`: the units the
  purchase grants, fixed in the row so that the SQL grants from the row.
- `TopupConfig { ownership, origin }`, an argument of `checkout_action` (L2).
- `Error::answer()` and the re-export of `Answer`.

### Changed

- `checkout_action(purchase, now, config)` re-checks every field of the stored
  request against the row and the configuration (L2).
- `PreparePurchase` has no `idempotency_key`: the key is
  `{application}_topup_{purchase_id}` (L4).
- A paid fact now wins over a failed or expired row (the money was collected); the
  credit is still given at most once.

### Removed

- `decide`, `AtomicDecision`, `Effect`, `Mismatch`, `Receipt`, `RecordReason`,
  `EconomicClaim`, `AtomicStore`, `apply_atomically`, `ApplyError`: the SQL
  contract replaces the host-written store (H1).
- The `sqlite_fixture_generator` example (it fed an adapter outside this
  repository); `examples/payments-sqlite` replaces it.
