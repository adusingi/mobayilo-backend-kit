---
type: Guide
title: stripe-protocol
description: Stripe webhook signature verification, typed top-up, refund and dispute facts, canonical request encoding and the shared SQL statement type, for Rust and Cloudflare Workers.
tags: [rust, payments, stripe, webhooks, cloudflare-workers]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T06:59:28+09:00" }
---

# stripe-protocol

The protocol layer of the payment crates. It verifies Stripe webhooks, reads the
facts of one-time top-ups (Checkout Sessions, refunds, failed refunds, disputes),
builds and re-checks the canonical Checkout request, and defines the SQL statement
type that `topup-payments` and `subscription-payments` use. It is pure: no HTTP, no
database, no runtime. It builds for `wasm32-unknown-unknown` with default features.

## What it guarantees

- **Raw-body HMAC first.** `verify_envelope` returns a `VerifiedEnvelope` only if a
  `v1` signature in `Stripe-Signature` is the HMAC-SHA256 of `"{t}." + raw body`
  under one of 1 to 4 secrets, and `t` is within 300 seconds of `now`. Nothing is
  parsed before the MAC check. The comparison is the constant-time `verify_slice` of
  `hmac` (`subtle`). Only this function makes a `VerifiedEnvelope`.
- **Rotation.** A secret outside 16 to 256 bytes is skipped, so one bad secret does
  not stop the others. If no secret is usable, the error is `InvalidInput`
  (configuration), not `Signature`. Call `check_secrets` at start-up.
- **Pinned API version.** Top-up events must have `api_version` `2024-06-20`
  (`SupportedVersion::Checkout2024_06_20`); any other version is refused.
- **Ownership.** Session events are read only when `metadata[<key>] = <value>` is
  this application's marker (`Ownership`). Others are `TopupFact::Ignored`. A
  session with this marker that is not a top-up (the subscription Checkout of the
  same application, or no `metadata[purchase_id]`) is `Ignored::NotTopup`, so the
  top-up and subscription crates of one application can share one marker value.
  The top-up endpoint never answers 5xx for the subscription endpoint's events.
- **Refunds and disputes never fail for another application's charge.** They are
  matched by `payment_intent`; no PaymentIntent, or another application's marker, is
  `Ignored`; a shape this crate does not support is `ChargeChange::Unsupported`,
  or `ChargeChange::UnsupportedDispute` (with the dispute id when it has one) for a
  dispute event, so the dispute can still be stored as open.
- **A lookup is not a webhook.** `parse_session_from_own_stripe_call` makes a
  `SessionLookup`, a different type from `VerifiedTopupEvent`, and only as the answer
  to the request the host sent (same session id, or same purchase id for a creation).
  **What it cannot prove:** where the bytes came from. A body that a browser sent
  passes every check, and the marker is no secret. Pass only the body that your own
  HTTPS client received from `api.stripe.com` for that request; never a body or a
  session object from a client.
- **Requests.** Values are form-encoded by `serde_urlencoded` (no parameter
  injection). Ids are `[A-Za-z0-9_-]{1,200}`. Return URLs are paths on a configured
  `ReturnOrigin`. Idempotency keys are `{application}_{kind}_{attempt}`.
  `checkout_request_matches` checks every field that `checkout_request` writes.
- **No customer data in `Debug`.** `Request` prints the body length only;
  `VerifiedEnvelope` does not print the object; `sql::Statement` and `sql::Value`
  print the SQL text and the kind of each parameter, never a bound value. Errors
  carry no input.
- **Typed answers.** `Error::answer()` gives `Answer::Reject` (400) for a bad
  signature and `Answer::Retry` (5xx) for faults on our side.

## Stripe dashboard settings

- Create one webhook endpoint per crate and application, with an **explicit API
  version**: `2024-06-20` for top-ups, `2026-08-26.dahlia` for subscriptions. In the
  Dashboard, choose the version when you add the endpoint; with the API, pass
  `api_version` to `POST /v1/webhook_endpoints`. An endpoint that follows the account
  default breaks every event when the account is upgraded.
- Put each endpoint's signing secret (`whsec_...`) in a Worker secret. During a
  rotation, pass the new and the old secret.
- On an account that several applications share, give each application its own
  ownership marker value (an identifier of at most 64 bytes), for example
  `Ownership { metadata_key: "application_owner", metadata_value: "example_app" }`.
  The top-up and the subscription endpoint of one application may use the same
  value.

## Use it

Most hosts use it through `topup-payments` or `subscription-payments`. Directly:

```rust
use stripe_protocol::{Answer, Ownership, SupportedVersion, verify_topup_event};

const OWNER: Ownership<'static> =
    Ownership { metadata_key: "application_owner", metadata_value: "example_app" };

fn read(raw: &[u8], header: &str, secrets: &[&[u8]], now: i64) -> Result<(), u16> {
    let version = SupportedVersion::Checkout2024_06_20;
    let event = verify_topup_event(raw, header, secrets, now, version, OWNER)
        .map_err(|error| if error.answer() == Answer::Reject { 400 } else { 500 })?;
    let _fact = event.fact(); // Session, Charge or Ignored (answer 200)
    Ok(())
}
```

## What the host must do itself

- Pass the body bytes exactly as received; read them before any JSON parsing.
- Use a correct clock for `now` (`Date.now() / 1000` on a Worker).
- Send requests with its secret key, the `Stripe-Version` header from
  `Request::version` and the `Idempotency-Key` from `Request::idempotency_key`.
- Never log request bodies or provider objects.
- Run the SQL statements on D1 or SQLite: those are supported. PostgreSQL is not
  supported in this release. A D1 adapter refuses a statement for which
  `Statement::safe_for_d1()` is false (an integer that a JavaScript number would
  round); no statement of the contracts comes near that limit.

## Risks you accept

- **The bytes of "your own" call.** A parser of a lookup answer cannot prove that
  its bytes came from Stripe. Pass only the body that your own HTTPS call received.
- **A stale Stripe answer** is not modelled: the crate trusts what Stripe says.
- **Leaked secrets.** Anyone with a webhook signing secret can sign events. Keep the
  secrets in Worker secrets and rotate them if they leak.
- **PostgreSQL is not supported.**

## Contract

The public API is frozen for the first release.

## Build and test

```sh
cargo test -p stripe-protocol
cargo clippy -p stripe-protocol --lib --target wasm32-unknown-unknown -- -D warnings
```
