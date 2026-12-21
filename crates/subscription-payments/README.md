---
type: Guide
title: subscription-payments
description: Monthly Stripe subscriptions for Rust and Cloudflare Workers — verify first, decide on a fresh lookup, store one guarded row per subscription in D1 or SQLite, and one access rule.
tags: [rust, payments, stripe, subscriptions, cloudflare-workers, d1, sqlite]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:15:32+09:00" }
---

# subscription-payments

Checkout for one monthly price, the customer and billing-portal requests, and the
webhook lifecycle. It is pure (no HTTP, no database dependency) and builds for
`wasm32-unknown-unknown`. It pins Stripe API version `2026-08-26.dahlia`.

## What it guarantees

- **Verify before anything.** `verify_subscription_event` needs nothing from the
  database: it checks the signature and the ownership marker and returns the
  verified subscription and customer ids. The host never parses an unverified body.
- **Not ours is 2xx.** Another application's subscription, an unknown event type,
  an unknown customer, or a price the host does not sell: an `Ignored` or
  `LifecycleOutcome::Ignore`, never an error. A terminal state on an unknown price
  is still applied.
- **Fresh state only.** `decide_lifecycle` takes a `FetchedSubscription`, which only
  `parse_subscription_from_own_stripe_call` makes, from Stripe's answer to the host's own
  `GET /v1/subscriptions/{id}`. The event's snapshot is never stored.
- **Cancellation is final.** One row per subscription, written by one guarded
  upsert: a terminal status (`canceled`, `incomplete_expired`) always applies and
  is never overwritten; an older fetch never overwrites a newer one. A stale or
  repeated event cannot restore access.
- **A second subscription keeps its access** when the first ends (one row each);
  `duplicates` lists the extra ones so the host can alert or refund.
- **One access rule.** `Status::grants_access` (`active`, `trialing`, `past_due`)
  and `access(rows, now, grace)`, which also ends access when the stored period
  is over (`RefreshFirst`: fetch again before you deny).
- **Requests.** Return URLs are paths on the configured origin. Idempotency keys
  are `{application}_{kind}_{attempt}`; a new Checkout attempt with the old id is
  refused. The marker is written to the session and the subscription.
- **Trials.** Offered only if the user flag, every local row and the whole
  customer history (bound to the customer) show no trial.
- **Typed answers.** `Error::answer()`: `Reject` for a bad signature, `Accept` for
  an unsupported shape (alert), `Retry` for the rest.

## Stripe dashboard settings

- Webhook endpoint with API version **`2026-08-26.dahlia`** (choose it when you add
  the endpoint, or pass `api_version` to `POST /v1/webhook_endpoints`). Not the
  top-up endpoint: that one pins `2024-06-20`.
- Events: `customer.subscription.created`, `customer.subscription.updated`,
  `customer.subscription.deleted`, `customer.subscription.paused`,
  `customer.subscription.resumed`.
- Billing → subscriptions and emails: choose what happens when all payment retries
  fail (cancel, or mark unpaid). `past_due` keeps access until then.
- Customer portal: do not allow quantity changes (quantity must be 1). Allow only
  the prices that the application lists in `known_prices`.

## Use it in a Worker with D1

Map each `sql::Statement` to a D1 prepared statement as in the `topup-payments`
README.

1. **Schema.** Put `sql::SCHEMA` in a D1 migration and apply it.
2. **Customer.** `plan_customer(beta, existing, CustomerRequest { user_id, email,
   ownership })`. For `Create(req)`, send it with the secret key, read `id` from the
   answer, and run `sql::insert_customer(id, user_id, livemode, now)`.
3. **Checkout.** Fetch every page of `subscription_list_request(customer, after)`,
   parse each with `parse_subscription_page_from_own_stripe_call`, join them with
   `CompleteHistory::from_pages`. Run `sql::select_user_subscriptions(user)` for
   `local`. `plan_checkout(CheckoutPlan { .., trial_used_by_user, .. })` with a new
   `attempt_id`. For `PersistAndSend(req)`, store the attempt, then send it.
4. **Webhook.** Read the raw body and `Stripe-Signature`.
   - `verify_subscription_event(..)`: `Ignored` → 200; `Err(e)` → 400 if
     `e.answer()` is `Reject`, else as `e.answer()` says.
   - `Lifecycle(event)`: run `sql::select_customer(event.customer_id())` (one
     statement); build `CustomerBinding` from the row, or `None`.
   - Send `subscription_lookup_request(event.subscription_id())`; on a transport
     failure answer 500. `parse_subscription_from_own_stripe_call(&body, &req, ownership)`.
   - `decide_lifecycle(&event, binding, &fresh, known_prices, now)`: `Ignore` →
     200; `Review` → 200 and alert; `Apply(batch)` → one `db.batch(..)` → 200, or
     500 if it fails. More than one row in the last result: a duplicate, alert.
5. **Access.** On each request, `sql::select_user_subscriptions(user)` → rows →
   `access(&rows, now, grace)`. On `RefreshFirst`, fetch and apply as in step 4,
   then check again; deny if it is still not `Granted`.
6. **Portal.** `portal_request(PortalRequest { customer_id, origin, return_path })`.

## What the host must do itself

- Authenticate the user; keep the user–customer mapping; choose prices and the
  trial length; keep a per-user `trial_used` flag if trial abuse matters.
- Hold a per-user lock (or accept the alert of `duplicates`) around Checkout.
- Send requests with its secret key; use a correct clock.
- Grant beta access; the crate only bypasses payment for it.
- The SQL is written and tested for SQLite (D1). PostgreSQL needs `$N` parameters
  instead of `?N` and has not been tested.

## Build and test

```sh
cargo test -p subscription-payments -p payments-sqlite
cargo clippy -p subscription-payments --lib --target wasm32-unknown-unknown -- -D warnings
```
