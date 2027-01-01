---
type: Guide
title: subscription-payments
description: Monthly Stripe subscriptions for Rust and Cloudflare Workers — verify first, decide on a fresh lookup, store one guarded row per subscription in D1 or SQLite, and one access rule.
tags: [rust, payments, stripe, subscriptions, cloudflare-workers, d1, sqlite]
---

# subscription-payments

Maintained by adusingi. AI tools wrote much of the code.

Checkout for one monthly price, the customer and billing-portal requests, and the
webhook lifecycle. It is pure (no HTTP, no database dependency) and builds for
`wasm32-unknown-unknown`. It pins Stripe API version `2026-08-26.dahlia`. **D1 and
SQLite are supported. PostgreSQL is not supported in this release.**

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
  `GET /v1/subscriptions/{id}`. The event's snapshot is never stored. The parser
  cannot prove where its bytes came from: pass only the body that your own HTTPS
  call received, never the event's `data.object`.
- **Cancellation is final.** One row per subscription, written by one guarded
  upsert: a terminal status (`canceled`, `incomplete_expired`) always applies, also
  for a subscription of an unsupported shape, and is never overwritten. A stale or
  repeated event cannot restore access.
- **Ordered by facts, never by a clock.** Each row has a `revision`. The host reads
  it with the customer row BEFORE the fetch. With the crate's own lookup request,
  the types allow no other order: `sql::select_customer(..)` gives a
  `CustomerQuery`, only its row makes the opaque
  `CustomerBinding`, only a binding makes the lookup request
  (`subscription_lookup_request(binding)` → `PendingLookup`), and the fetched state
  carries the revision to the upsert (a `Request` that the host builds itself can
  still be sent before the read; do not). An unchanged revision at the batch proves
  that the fetch is the newest. Otherwise Stripe's facts decide: nothing
  returns to `incomplete`, and `current_period_start` only moves forward. If
  nothing decides, the row is `unsettled` and `access` answers `RefreshFirst`
  (never `Denied`); `decide_refresh` settles it.
- **A refresh always ends.** `decide_refresh` reads Stripe's 2xx subscription and
  gives a batch in every case: `Apply`, or `Hold` when it cannot be stored (a price
  you do not sell, a contradiction, a shape the crate does not read). An error
  answer (a status other than 2xx, or Stripe's error JSON: a 429, a 5xx, a 401) is
  `Err(Error::ProviderAnswer)`: nothing is written and the row still asks for a
  refresh. `Hold` marks
  the row `held`: `access` then judges the stored state alone and never asks for a
  refresh of it. A refresh that reads a subscription writes the row, so it costs at
  most one Stripe call per write; a failed refresh (`Err`) writes nothing, so it
  costs one call per attempt: throttle those yourself. The next write
  clears `held`. Every batch reads back the row's `unsettled` and `held` flags in
  its second statement, so the host learns the truth. A stale `incomplete` never
  replaces `active`, and an older `active` never hides a newer `unpaid`.
- **A second subscription keeps its access** when the first ends (one row each);
  `duplicates` lists the extra ones so the host can alert or refund.
- **One access rule.** `access(rows, now, grace, PastDuePolicy)`: `active` and
  `trialing` grant (`Status::grants_access`); `past_due` grants only inside the
  owner's window, `PastDuePolicy::Grace { days: 7 }` by default (or `Deny`; at most
  31 days, never unlimited). The window starts when the database first stores
  `past_due` (the database clock: Stripe gives no "failed since" fact). It is later
  than the real failure by the delivery delay, never earlier. It stays fixed through
  every state that does not pay (new periods, `unpaid`, a plan change) and only a
  stored `active` or `trialing` clears it. When the stored period is over, or the row
  is unsettled, the answer is `RefreshFirst`: fetch again before you deny. A
  `past_due` row outside its window also answers `RefreshFirst` when its last write
  (`written_at`, the database clock) is more than `PAST_DUE_RECHECK_SECONDS` (one
  day) old, so a lost recovery is found with at most one Stripe call a day. `now` is
  the wall clock in Unix seconds, compared with those database times; a difference
  between the two clocks moves the window by that much (seconds on Workers with D1).
- **Requests.** Return URLs are paths on the configured origin. Idempotency keys
  are `{application}_{kind}_{attempt}`; a new Checkout attempt with the old id is
  refused. The customer key is `{application}_customer_{user_id}_{attempt}`: keep
  the number on retries, take the next one only after Stripe refused the request.
  The marker is written to the session and the subscription; the top-up endpoint
  ignores this session, so both crates may share one marker value.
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
  fail (cancel, or mark unpaid). `past_due` keeps access only inside the
  `PastDuePolicy` window, also with "leave the subscription past-due".
- Customer portal: do not allow quantity changes (quantity must be 1). Allow only
  the prices that the application lists in `known_prices`.

## Use it in a Worker with D1

[`worker-host`](../worker-host/README.md) (feature `stripe-protocol`) runs each
`sql::Statement`. For an adapter of your own, see the `topup-payments` README.

1. **Schema.** Put `sql::SCHEMA` in a D1 migration and apply it.
2. **Customer.** `plan_customer(beta, existing, CustomerRequest { user_id, email,
   ownership, attempt })`. For `Create(req)`, send it with the secret key, read `id` from the
   answer, and run `sql::insert_customer(id, user_id, livemode, now)`.
3. **Checkout.** Fetch every page of `subscription_list_request(customer, after)`,
   parse each with `parse_subscription_page_from_own_stripe_call`, join them with
   `CompleteHistory::from_pages`. Run `sql::select_user_subscriptions(user)` for
   `local`. `plan_checkout(CheckoutPlan { .., trial_used_by_user, .. })` with an
   `attempt_id` that never repeats for the user (the attempt row's primary key). For `PersistAndSend(req)`, store the attempt, then send it.
4. **Webhook.** Read the raw body and `Stripe-Signature`.
   - `verify_subscription_event(..)`: `Ignored` → 200; `Err(e)` → 400 if
     `e.answer()` is `Reject`, else as `e.answer()` says.
   - `Lifecycle(event)`: `let query = sql::select_customer(event.customer_id(),
     event.subscription_id())?`; run `query.statement()` (one statement) BEFORE the
     fetch. No row: answer 200 (`UnknownCustomer`) and fetch nothing. Otherwise
     `query.binding(|column| /* the row's value of that column */)?`.
   - `let pending = subscription_lookup_request(binding)`; send
     `pending.request()`; on a transport failure answer 500.
     `parse_subscription_from_own_stripe_call(status, &body, &pending, ownership)`
     with the HTTP status of the answer: a non-2xx answer is a failure
     (`Err`, answer 500).
   - `decide_lifecycle(&event, &fresh, known_prices, now)`: `Ignore` → 200;
     `Review` → 200 and alert; `Apply(batch)` → one `db.batch(..)` → 200, or 500 if
     it fails. More than one row in the last result: a duplicate, alert.
     `unsettled = 1` and `held = 0` in the second result: refresh now (for example
     in `ctx.wait_until`), as in step 5.
5. **Access.** On each request, `sql::select_user_subscriptions(user)` → rows →
   `access(&rows, now, grace, PastDuePolicy::default())` with `now` from the wall
   clock. On `RefreshFirst`, for each row that is unsettled, over its period, or
   `past_due` outside its window: `sql::select_customer(customer,
   subscription)` and its binding, `subscription_lookup_request(binding)`, the
   fetch, then `decide_refresh(&pending, status, &body, ownership, known_prices,
   now)` and its batch (`Apply` or `Hold`; on `Hold`, alert an operator); then check
   again, once. A non-2xx answer is a failure. If the refresh fails (`Err`, which
   includes every error answer of Stripe, or the transport), show a temporary error
   rather than a denial, and do not refresh in a loop. `sql::SELECT_HELD_SUBSCRIPTIONS`
   lists the held rows for the operator.
6. **Portal.** `portal_request(PortalRequest { customer_id, origin, return_path })`.
7. **Prune.** Once a day, `sql::prune_subscriptions(now, sql::PRUNE_MIN_AGE_SECONDS)`:
   deletes old ended rows that never had a trial.
8. **Monitor.** Alert on the rate of `Retry` answers: a revoked API key makes every
   subscription event fail, and Stripe disables an endpoint that keeps failing.

## What the host must do itself

- Authenticate the user; keep the user–customer mapping; choose prices and the
  trial length; keep a per-user `trial_used` flag if trial abuse matters.
- Hold a per-user lock (or accept the alert of `duplicates`) around Checkout.
- Send requests with its secret key. The clock serves the signature window and
  audit only; it orders nothing.
- Grant beta access; the crate only bypasses payment for it.
- Use D1 or SQLite. PostgreSQL is not supported in this release.

## Risks you accept

- **A stale Stripe answer.** The ordering proof trusts that each answer of Stripe's
  API is Stripe's state when it was read. An answer that is itself out of date is not
  modelled.
- **An extra Stripe call.** When two changes of one period cross, the row is
  `unsettled`, and the next access check makes one Stripe call to settle it.
- **The grace window is late by the delivery delay.** The `past_due` window starts
  when your database stores the failure, not when the card failed. If the failure
  event is late, or lost until a refresh, the customer keeps access for that much
  longer. If a recovery is never stored and the next renewal fails too, the window
  still counts from the first failure.
- **A held row is judged as stored.** When a refresh cannot store Stripe's 2xx
  subscription (for example a price you added in Stripe but not to `known_prices`),
  the stored state decides until the next write: an ended period is denied, not
  refreshed, and a row that was unsettled can **grant** on its stale state until its
  stored period ends. Alert on held rows and fix the cause. An error answer of
  Stripe never holds a row.
- **A lost recovery costs up to a day.** If the event of a payment after `past_due`
  is lost, the payer is denied once the window ends, until the next check at least a
  day after the row's last write refreshes it. A lost recovery from `unpaid` is not
  rechecked: it waits for the next write. Refresh on a support request ("I paid").
- **A failed refresh is retried by you.** An `Err` writes nothing, and `access`
  asks again at the next check: without a throttle of your own (for example one
  attempt per row a minute), an outage of Stripe costs one call per access check.
- **Two clocks.** `access` compares your `now` with times of the database clock. A
  fixed, replayed or skewed `now` moves the grace window and the recheck.
- **The bytes of "your own" call.** The lookup parser cannot prove that its bytes
  came from Stripe, nor that they answer the crate's own request. Pass only the
  status and body that your own HTTPS call for `pending.request()` received, and
  send it only after the binding was read.
- **PostgreSQL is not supported.**

## Contract

The SQL contract and the public API are frozen for the first release. A table made
by an earlier, unreleased contract must be dropped and made again; from the first
release on, every schema change comes with a numbered migration.

## Build and test

```sh
cargo test -p subscription-payments -p payments-sqlite
cargo clippy -p subscription-payments --lib --target wasm32-unknown-unknown -- -D warnings
```
