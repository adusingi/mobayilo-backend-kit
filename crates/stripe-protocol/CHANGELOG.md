---
type: Changelog
title: stripe-protocol changelog
description: Changes of the stripe-protocol crate, newest first.
tags: [rust, payments, stripe, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

No change; the version follows the workspace.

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

No code change; the same API as 0.1.0. One intra-doc link in the documentation of
`lookup` now names `crate::VerifiedTopupEvent`.

## 0.1.0 — 2026-12-22

First release. Supported databases: Cloudflare D1 and SQLite.

### Ticket 14 (final reviews)

- The `compile_fail` doctest of `SessionLookup` names its error code (`E0308`,
  F9). No API change.

### Ticket 13 (third-round review)

The contract is frozen for the first release. No release exists yet: drop and
recreate every table made by an earlier contract (`sql::SCHEMA` changed). From the
first release on, every schema change comes with a numbered migration.

- Added `ChargeChange::UnsupportedDispute { dispute_id }`: an unreadable dispute
  object keeps its id, so the SQL contract can store the dispute as open (P-L3).
- `sql::Statement` and `sql::Value` `Debug` print the SQL text and the kind and
  length of each parameter, never a bound value (P-N1).

### Ticket 11 (second-round review)

- Added `Ignored::NotTopup`: a session with this application's marker that is
  not a top-up (another mode, or no `metadata[purchase_id]`) is ignored instead
  of an `Error::Envelope` (5xx). One marker can serve both payment crates (R-M1).
- Renamed `parse_session_response` to `parse_session_from_own_stripe_call`; its
  docs and `SessionLookup`'s say what the parser cannot prove (R-L1).
- Added `sql::MAX_SAFE_INTEGER` and `Statement::safe_for_d1` (R-N2).
- Docs: D1 and SQLite are supported; PostgreSQL is not in this release (R-N1).

### Ticket 09

Fixes of the payments security review (ticket 09). No application used the crate,
so the API changed without a deprecation period.

#### Added

- `TopupFact::Charge(ChargeFact)` with `ChargeChange::{Refunded, RefundFailed,
  Dispute, Unsupported}` and `DisputeStatus`, for `charge.refunded`,
  `refund.failed` (and refund updates with status `failed`) and the
  `charge.dispute.*` events (findings M2, M4).
- `Ignored` (`EventType`, `NotOwned`, `NoPayment`) inside `TopupFact::Ignored`.
- `SessionLookup` and `parse_session_response(raw, &request, ownership)` (L1).
- `Answer` (`Accept`, `Retry`, `Reject`) and `Error::answer()` (N5).
- `check_secrets` for a start-up check of the webhook secrets (N3).
- `idempotency_key(ownership, kind, attempt)` (L4) and `ReturnOrigin::url(path)` (L3).
- `Ownership::validate` is public.
- `sql::{Statement, Value}`, the statement type of the SQL contracts, and
  `sql::highest_parameter` for tests.

#### Changed

- `TopupFact::Refund(RefundFact)` is replaced by `TopupFact::Charge(ChargeFact)`;
  `TopupFact::Ignored` now carries a reason.
- A refund or dispute without a PaymentIntent, or with another application's
  marker, is `Ignored`, and an unsupported shape is `ChargeChange::Unsupported`,
  instead of an error (M2).
- Session events check the ownership marker before anything else; malformed
  metadata of another application is `Ignored`, not an error.
- `verify_envelope` skips a secret outside 16 to 256 bytes; with no usable secret it
  returns `InvalidInput` instead of `Signature` (N3).
- `Checkout` has no `idempotency_key` field: the key is
  `{application}_topup_{purchase_id}` (L4). `Ownership::metadata_value` must be an
  identifier of at most 64 bytes; `user_id` is a reserved key.
- `ExpectedCheckoutRequest` has `ownership` and `origin` instead of
  `idempotency_key`; `checkout_request_matches` checks every written field and
  refuses unknown keys (L2).
- `session_lookup_request` requires a `cs_` id.
- `Debug` of `Request` and `VerifiedEnvelope` no longer prints the body or the
  object (N2).
- `VerifiedTopupEvent::event_type()` added; a lookup is no longer a
  `VerifiedTopupEvent`.

#### Removed

- `parse_authenticated_topup_lookup` (use `parse_session_response`) and `RefundFact`.
