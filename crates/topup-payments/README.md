---
type: Guide
title: topup-payments
description: One-time Stripe Checkout top-ups for Rust and Cloudflare Workers, with the D1 and SQLite storage contract that credits a payment at most once and takes the credit back on a refund or dispute.
tags: [rust, payments, stripe, credits, cloudflare-workers, d1, sqlite]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T07:47:28+09:00" }
---

# topup-payments

A customer buys a pack of credits with Stripe Checkout. This crate prepares the
purchase row and the exact Checkout request, chooses the only safe next step, and
gives the exact SQL that stores every verified event. It is pure (no HTTP, no
database dependency) and builds for `wasm32-unknown-unknown`. The host runs the SQL
with its own driver: `db.batch(..)` on D1, one transaction on SQLite. **D1 and
SQLite are supported. PostgreSQL is not supported in this release.**

## What it guarantees

- **Never credited twice.** Each event is ONE batch. The guard is on the purchase
  row: `granted_units` moves to the entitlement (view `topup_entitlements`) by one
  guarded `UPDATE`, and the ledger entry has the key `(purchase_id, seq)`. A Stripe
  retry, `checkout.session.completed` plus `async_payment_succeeded`, and the host's
  own lookup credit at most once, in any order, interleaved or in parallel. The
  ledger sum of a purchase always equals its `granted_units`.
- **No credit kept after a refund.** `charge.refunded` reverses the refunded share
  (rounded in favour of the merchant). A refund that arrives **before** the
  completion is stored by PaymentIntent, so the completion credits nothing.
- **Disputes.** An open or lost dispute withdraws the credit; a won dispute (or a
  closed inquiry) restores it. A dispute that Stripe closed is final. A dispute whose
  object the crate cannot read is stored as open, so its credit stays withheld until
  a readable event or an operator closes it. Stripe's next readable event wins over
  an operator's close. `SELECT_REVIEW` lists every purchase with an open or lost
  dispute, also one that arrived before the purchase was bound.
- **Failed refunds** are notices (`SELECT_REVIEW`); the crate never restores credit
  by itself after a refund.
- **Contradictions never credit.** A session whose target, customer, amount,
  currency, mode, session or PaymentIntent differs from the row flags the row for
  review. A paid purchase never moves back.
- **Not ours is 2xx.** Another application's session, this application's
  subscription Checkout (same marker), an unknown event type, a refund or dispute
  without a PaymentIntent: `Plan::Ignore`, store nothing.
- **A held credit can be released.** A refund or dispute object of a shape the crate
  cannot read holds the credit (0 units) and flags the purchase.
  `sql::SELECT_HELD_PURCHASES` lists the held purchases (with `open_disputes`); after
  an operator checked the charge in Stripe, `sql::release_charge_hold(ChargeReview {
  .. }, now)` sets the charge facts and settles in one batch. The release is refused
  while a dispute of the payment is open (its first statement then returns no row).
  `sql::resolve_dispute(DisputeReview { .. }, now)` closes a dispute that no readable
  event closed; a later readable event of Stripe replaces that close.
- **Money records are kept.** Refund, dispute and failed-refund rows are never
  pruned, so a refund that arrived before its purchase was bound still counts when
  a late lookup binds it, at any age.
- **The stored request is re-checked** in full before it is resent
  (`checkout_action`).

The proof is `examples/payments-sqlite`: real SQLite, D1 style (no interactive
transaction; deliveries interleave between atomic units). It runs every
interleaving of retries, two event types, a lookup and a refund, and six
concurrent connections.

## Stripe dashboard settings

- Webhook endpoint with API version **`2024-06-20`** (choose it when you add the
  endpoint, or pass `api_version` to `POST /v1/webhook_endpoints`).
- Events: `checkout.session.completed`, `checkout.session.async_payment_succeeded`,
  `checkout.session.async_payment_failed`, `checkout.session.expired`,
  `charge.refunded`, `refund.failed`, `charge.dispute.created`,
  `charge.dispute.updated`, `charge.dispute.closed`,
  `charge.dispute.funds_withdrawn`, `charge.dispute.funds_reinstated`.
- Use a separate endpoint (and secret) for subscriptions: they pin another version.
  Both endpoints may use the same ownership marker value.

## Use it in a Worker with D1

The D1 adapter maps each `Statement` to a prepared statement:

```rust
// Sketch for the `worker` crate.
fn prepare(db: &D1Database, statement: &sql::Statement) -> worker::Result<D1PreparedStatement> {
    if !statement.safe_for_d1() {
        return Err("an integer above 2^53 would be rounded".into()); // never in this contract
    }
    let values: Vec<JsValue> = statement.params().iter().map(|value| match value {
        sql::Value::Null => JsValue::NULL,
        sql::Value::Integer(n) => JsValue::from_f64(*n as f64), // amounts, units, times
        sql::Value::Text(text) => JsValue::from_str(text),
    }).collect();
    db.prepare(statement.sql()).bind(&values)
}
```

1. **Schema.** Put `sql::SCHEMA` in a D1 migration and apply it.
2. **Configuration.** Worker secrets: the Stripe secret key and the endpoint's
   `whsec_...` secret(s). Call `stripe_protocol::check_secrets` at start. Fix the
   `TopupConfig { ownership, origin }` of the application.
3. **Prepare.** After the user is authenticated, look up the price and the units
   of the product yourself, then `prepare_purchase(PreparePurchase { .. })`. Run
   `sql::insert_purchase(&record)` as one statement and wait for it.
4. **Send.** `checkout_action(&record, now, config)` gives `SendSameRequest(req)`.
   `POST https://api.stripe.com{req.path}` with `Authorization: Bearer <secret
   key>`, `Stripe-Version: req.version.as_str()`, `Idempotency-Key:
   req.idempotency_key`, and the form body. On a lost response, call
   `checkout_action` again: it resends the same request inside the safe window.
5. **Bind the session.** `parse_session_from_own_stripe_call(&body, &req, ownership)`
   with the body that your own HTTPS call received (never a body from a client: the
   parser cannot tell, and a forged body would credit units), then
   `db.batch(sql::plan_lookup(&lookup, now)?.statements())`. Redirect the browser
   to `lookup.url()`.
6. **Webhook.** Read the raw body bytes and `Stripe-Signature`.
   `verify_topup_event(..)`: on `Err(e)`, answer 400 if `e.answer()` is `Reject`,
   else 500. `sql::plan_event(&event, now)`: `Ignore` → 200. `Store(batch)` → one
   `db.batch(..)` of all its statements → 200; if the batch fails → 500 (Stripe
   retries; a repeated batch changes nothing). The last result's rows are the ledger
   entries this delivery wrote (`target_id`, `product_code`, `units`).
7. **Success page.** Never credit from the redirect. Show "processing", or do a
   server-side lookup: `session_lookup_request(session_id)`, then step 5.
8. **Balance.** `sql::select_balance(target, product)`.
9. **Review.** From a cron trigger or an admin page, run `sql::SELECT_REVIEW`,
   `sql::SELECT_RECEIPT_REVIEW` and `sql::SELECT_HELD_PURCHASES` and alert on any
   row. `SELECT_REVIEW` also lists a ledger whose sum differs from `granted_units`
   (an adapter that split a batch).
10. **Prune.** Once a day, run `sql::prune(now, sql::PRUNE_MIN_AGE_SECONDS)` as one
   batch: it deletes old receipts only. It never deletes a purchase, a ledger entry,
   or a refund, dispute or failed-refund row (also those of other applications on
   the same Stripe account: the crate cannot tell them from an own payment that is
   not bound yet).

The session batch is: (1) `RECORD_RECEIPT`; (2) `FLAG_SESSION_MISMATCH`; (3)
`APPLY_SESSION` — `UPDATE topup_purchases … WHERE purchase_id = ?1 AND <every field
matches> … RETURNING state`; (4) `SETTLE` — `UPDATE … SET granted_units =
e.entitled … WHERE granted_units <> e.entitled`; (5) `RECORD_LEDGER` — `INSERT …
SELECT … ON CONFLICT(purchase_id, seq) DO NOTHING RETURNING …`. Refund and dispute
batches store the charge fact by PaymentIntent, then run (4) and (5).

## What the host must do itself

- Authenticate the user and choose the target, the price and the units; never take
  them from the browser.
- Run each batch as ONE D1 `batch` (or one SQLite transaction); never split it.
- Send the requests to Stripe with its secret key; use a correct clock.
- Spend credits in its own table (balance = ledger sum − spent). A reversal can make
  the balance negative; decide what that means (block, or allow debt).
- Act on review rows: answer disputes, decide about failed refunds.
- Use D1 or SQLite. PostgreSQL is not supported in this release: besides `$N`
  parameters, its default isolation lets a refund batch and a completion batch miss
  each other's rows, and `credit_units * refunded_minor` can overflow `INTEGER`.

## Risks you accept

- **A stale Stripe answer.** The crate trusts what Stripe's API and events say. It
  does not model a Stripe answer that is itself out of date.
- **The bytes of "your own" call.** `parse_session_from_own_stripe_call` cannot prove
  that its bytes came from Stripe. If your code passes a body that a browser sent, a
  forged body can credit units.
- **An unreadable top-up session gets 5xx.** If Stripe sends a top-up session of
  this application that the crate cannot read, the answer is 5xx and Stripe retries
  until it stops. Watch the rate of `Retry` answers.
- **Storage grows.** Refund and dispute rows of every payment on the Stripe account
  are kept for good. The rows are small.
- **Operator work.** A charge or dispute shape the crate cannot read holds the
  credit. A person must check it in Stripe and release it. An unreadable dispute
  without an id must be closed by hand.
- **An operator's close stands until Stripe speaks.** A dispute closed with
  `resolve_dispute` keeps that state until a readable event of the same dispute
  arrives; then Stripe's status wins. If no readable event ever comes (an unreadable
  object, or an `unknown_…` id), a wrong close by the operator is final: read the
  closed state in the Stripe dashboard, never `under_review`.
- **A lost dispute stays a review row.** `SELECT_REVIEW` lists open and lost
  disputes; a lost one stays listed for good. Mark it handled in your own table.
- **A negative balance.** A refund or a lost dispute after the credits were spent
  takes them back, so a balance can go below zero. You decide what that means.
- **PostgreSQL is not supported.**

## Contract

The SQL contract and the public API are frozen for the first release. A table made
by an earlier, unreleased contract must be dropped and made again; from the first
release on, every schema change comes with a numbered migration.

## Build and test

```sh
cargo test -p topup-payments -p payments-sqlite
cargo clippy -p topup-payments --lib --target wasm32-unknown-unknown -- -D warnings
```
