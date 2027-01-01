---
type: Part
title: "crate stripe-protocol"
description: "Runtime-neutral Stripe protocol facts: webhook signature verification, typed events and canonical request encoding."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `stripe-protocol`

# crate `stripe-protocol`

- Kind: crate
- Output: library
- Code: [`crates/stripe-protocol/src/lib.rs`](../../../crates/stripe-protocol/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Runtime-neutral Stripe protocol facts: webhook signature verification, typed events and canonical request encoding.

The doc comment:

> Runtime-neutral Stripe protocol facts for one-time top-ups.
>
> Hosts own credentials, clocks, transport, persistence, account mapping,
> authorization, product policy and refund policy. Requests carry an explicit
> supported Stripe version. A [`VerifiedEnvelope`] can only be created by
> raw-body signature verification, so later modules can reuse the HMAC and
> envelope checks without reimplementing them.
>
> Modules: `checkout` builds Checkout requests, `checkout_check` re-checks a
> stored one, `envelope` verifies webhook signatures, `topup` reads one-time
> top-up facts, `lookup` reads the answers to the host's own calls,
> `charge` reads refunds and disputes, [`sql`] holds the
> statement type that the payment crates share.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `subscription-payments`](subscription-payments.md) · exact · Cargo dependency, `use` line, path in the code, and 9 relations of parts inside · [`crates/subscription-payments/Cargo.toml:14`](../../../crates/subscription-payments/Cargo.toml#L14)
- [crate `topup-payments`](topup-payments.md) · exact · Cargo dependency, `use` line, path in the code, and 7 relations of parts inside · [`crates/topup-payments/Cargo.toml:12`](../../../crates/topup-payments/Cargo.toml#L12)
- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/worker-host/Cargo.toml:27`](../../../crates/worker-host/Cargo.toml#L27)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::this
  crate__subscription_payments("crate subscription-payments · library")
  crate__topup_payments("crate topup-payments · library")
  crate__worker_host("crate worker-host · library")
  crate__subscription_payments --> crate__stripe_protocol
  crate__topup_payments --> crate__stripe_protocol
  crate__worker_host --> crate__stripe_protocol
  classDef this stroke-width:3px
```

## Inside

This part has 9 parts inside, 3 related parts outside and 13 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `stripe-protocol::checkout_check`](stripe-protocol/checkout_check.md) · Re-checks a stored Checkout request before it is resent, and builds the lookup request of a session. · uses 1, used by 0
- [module `stripe-protocol::envelope`](stripe-protocol/envelope.md) · Webhook signature verification and the verified event envelope. · uses 1, used by 0
- [module `stripe-protocol::lookup`](stripe-protocol/lookup.md) · Answers to the host's own authenticated API calls: a Checkout Session (creation or lookup) and the account. · uses 2, used by 0
- [module `stripe-protocol::sql`](stripe-protocol/sql.md) · The statement type of the SQL contracts in `topup-payments` and `subscription-payments`. · uses 0, used by 3
- [module `stripe-protocol::topup`](stripe-protocol/topup.md) · One-time top-up facts from verified webhooks (the host's own session lookups are in `lookup`). · uses 2, used by 0

### Row 2

- [module `stripe-protocol::charge`](stripe-protocol/charge.md) · Refund, failed-refund and dispute facts, keyed by the PaymentIntent. · uses 2, used by 1
- [module `stripe-protocol::checkout`](stripe-protocol/checkout.md) · Checkout Session requests: the trusted return origin, the ownership marker, idempotency keys and the canonical creation request. · uses 0, used by 3
- [module `stripe-protocol::json`](stripe-protocol/json.md) · Small JSON field readers that map a missing or wrong field to an error. · uses 0, used by 4
- [module `stripe-protocol::topup_object`](stripe-protocol/topup_object.md) · Readers of Checkout Session and Charge objects inside a top-up event. · uses 2, used by 2
