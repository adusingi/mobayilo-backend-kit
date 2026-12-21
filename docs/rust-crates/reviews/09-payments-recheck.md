---
type: Review
title: "09 — Second-round security review of the payment crates"
description: Adversarial recheck of the ticket-09 fixes in stripe-protocol, topup-payments, subscription-payments and payments-sqlite, with reproduced new findings and verdicts.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T00:59:08+09:00" }
---

# 09 — Second-round security review: payment crates

Scope: `crates/stripe-protocol`, `crates/topup-payments`, `crates/subscription-payments`,
`examples/payments-sqlite` on branch `fix/rust-crates-payments-review` (head `e365b57`).
Sources: [the first review](04-payments.md) and [ticket 09](../tickets/09-payments-review-fixes.md).
I wrote none of this code and did not do the first review.

Method: I read all the source files. I ran the author's tests. Then I wrote nine attack
tests in a throwaway crate outside git (`target/scratch/recheck-pay/tests/recheck.rs`,
path dependencies, own HMAC signing, real SQLite files with up to 8 connections). Each test
asserts the behaviour that I describe. "Reproduced" means that such a test passed.
"Reasoned" means that I did not run it.

## Verdicts

| Crate | Verdict |
| --- | --- |
| `stripe-protocol` | **Accept after fixes** (R-M1). The signature core is unchanged and correct. |
| `topup-payments` | **Accept.** Exactly-once credit holds under real races (R1). Fix the Low items later. |
| `subscription-payments` | **Accept after fixes** (R-M2, R-M3). |
| `payments-sqlite` | **Accept after fixes**: take `fetched_at` after the Stripe call (R-M2). |

## First-round findings

| Id | Status | Evidence |
| --- | --- | --- |
| H1 | **Fixed** | One batch per event. The guard is in SQL on the purchase row (`SETTLE` + `RECORD_LEDGER`, `statements.rs:120-138`). The webhook path has no read that authorizes anything. Reproduced (`r1`): 30 rounds × 8 connections. Every delivery first reads the row (all 8 see `pending`). Then a barrier releases them. They run 3 × `completed`, 3 × `async_payment_succeeded` and 2 lookups. Each round gives exactly one ledger row, `granted_units = 100 = SUM(units)`. The guard in the batch is enough by itself: `SETTLE` reads the entitlement inside the same transaction, so a stale read before the batch cannot cause a credit. Replaying an old batch adds nothing: `SETTLE` is a no-op and `(purchase_id, settle_seq)` conflicts. A `seq` cannot repeat or be skipped while each batch runs whole (see walk-through, step 6). This holds only on SQLite/D1 serial semantics. On PostgreSQL see R-N1. |
| H2 | **Fixed** | `verify_subscription_event` needs no host input (`event.rs:100-144`). Foreign markers, unknown types, unknown customers and unknown prices give `Ignored`/`Ignore`. The author's tests pass. A new foreign-event 5xx exists on the **top-up** side (R-M1). |
| M1 | **Fixed** | Refunds and disputes are stored by PaymentIntent and read by the view. The author's 180-interleaving test passes. `r5` (48 orders of two disputes, with the completion first or last) always ends at the full credit after won/closed. |
| M2 | **Fixed** | `charge.rs:101-112`: the PaymentIntent is read first. No PI gives `Ignored`. Another marker gives `Ignored`. An odd shape gives `Unsupported`. That rule has a cost (R-L2). |
| M3 | **Fixed (accidental misuse); residual Low** | The event exposes no snapshot, and `FetchedSubscription` has private fields. But the event's own `data.object` bytes, passed as "the response", are accepted (`r8`, R-L1). An ordering hole remains for non-terminal states (R-M2). |
| M4 | **Fixed** | `ChargeChange::{Dispute, RefundFailed}`. Open/lost gives 0, won/inquiry closed restores, and closed is final (`UPSERT_DISPUTE`). Reproduced in `r5`. |
| L1 | **Partly fixed** | `SessionLookup` is a distinct type. But `parse_session_response` cannot know where the bytes came from. A forged body from the browser, passed with `session_lookup_request(..)` or with a hand-built `Request` (all fields are `pub`), credits 100 units (`r3`). Only documented (R-L1). |
| L2 | **Fixed** | `checkout_request_matches` refuses unknown or duplicate keys and checks the marker, quantity and URLs. `validate_record` calls it (`purchase.rs:196-227`). The author's tests pass. |
| L3 | **Fixed** | Subscription and portal URLs are `ReturnOrigin::url(path)` (`requests.rs:59-62`, `:103-104`). |
| L4 | **Fixed** | Keys are `{app}_{kind}_{attempt}`. A new attempt equal to the last attempt's id is refused (`checkout.rs:251-256`). Only the *last* attempt is compared; an older id can be reused (Note). |
| L5 | **Fixed** | History items are bound to the customer (`checkout.rs:100`, `lookup.rs:125`). `trial_used_by_user` and the `trial_used` flag on each row. |
| L6 | **Fixed** | One row per subscription. `access` grants if any row grants. `duplicates` and the batch's live list. |
| N1–N5 | **Fixed**, with one exception | `CustomerRequest` still derives `Debug` (`requests.rs:11`), so it prints the email (R-N3). |

## New findings

### Medium

#### R-M1 — The application's own subscription Checkout gives a hard 5xx on the top-up endpoint

- **Where:** `crates/stripe-protocol/src/topup.rs:155-161` and `topup_object.rs:33-35`.
- **Reproduction:** reproduced (`r2`). `subscription_payments::checkout_request` writes
  `metadata[application_owner]=example_app` on the session. That session's
  `checkout.session.completed` (`mode: subscription`) reaches the top-up endpoint. That
  endpoint must listen to `checkout.session.completed`, and Stripe sends it every session
  of the account. `is_owned` is true, so `session_fact` refuses `mode != "payment"` with
  `Error::Envelope`. The answer is `Answer::Retry`, and `handle_topup_webhook` answers
  `Retry` too.
- **Impact:** an application that sells both top-ups and subscriptions, and uses one
  ownership marker, fails one delivery for every subscription signup. The docs call the
  marker "unique to this application", so one marker is the natural choice. Stripe retries
  each failed delivery for 3 days. The alerts hide real faults, and Stripe can warn about
  or disable the endpoint (reasoned from Stripe's documented behaviour). This is the H2/M2
  class ("foreign events return 5xx") that ticket 09 set out to close.
- **Fix:** when the marker matches but `mode` is not `payment` (or `metadata.purchase_id`
  is missing), return `TopupFact::Ignored(Ignored::NotOwned)` (or a new
  `Ignored::OtherMode`). Add a test with the exact session that `subscription-payments`
  makes. Also document separate marker values per crate, or that sharing one is safe.

#### R-M2 — Non-terminal subscription states are ordered by host time, so a stale fetch wins

- **Where:** `crates/subscription-payments/src/sql.rs:71-73` (guard
  `subscriptions.fetched_at <= excluded.fetched_at`); `examples/payments-sqlite/src/subscription.rs:53,88`
  (`now` is taken before the Stripe call and stored as `fetched_at`).
- **Reproduction:** reproduced, two cases.
  - `r6`: `updated` (fetch saw `active`) commits, then `created` (fetch saw `incomplete`)
    commits in the same second. The stored status is `incomplete`. `access` gives
    **`Denied`**, not `RefreshFirst`, a day later. The customer pays and has no access
    until the next event, which can be a month away. `created` + `updated` within one
    second is the normal Checkout sequence. A fetch that runs fast on `created` can see
    `incomplete` before the first invoice is paid (reasoned).
  - `r7`: delivery A starts at `NOW` and its fetch is slow. It sees the newer state
    `unpaid`. Delivery B starts at `NOW+1`, its fetch is fast, and it sees the older
    `active`. B commits first. A is refused (`NOW < NOW+1`). The stored row stays
    `active`, and access is granted until the period ends.
- **Why the author's model missed it:** the interleaving tests fix each delivery's fetched
  state in advance and treat the fetch as no unit. They test only terminal against
  non-terminal, and a terminal status always wins. The fetch is a read before the batch,
  and the guard in the batch compares host clocks, not Stripe order. The ticket admits
  "last writer wins in one second". The impact (a payer denied for a month) is not stated.
- **Fix:** (1) In the SQL, never write `incomplete` over a row that is not `incomplete`.
  In Stripe's state graph nothing returns to `incomplete`, so this guard is safe. (2)
  Document, and do in the example, that `now` for `decide_lifecycle` is taken **after**
  the response arrives. Use milliseconds or a strict `<` with a re-fetch on a tie. (3)
  Make `access` give `RefreshFirst`, not `Denied`, when a non-terminal row that does not
  grant access (`incomplete`, `unpaid`, `paused`) is the newest row. A paying user then
  causes a fresh fetch instead of a silent denial. (4) Optional: after the batch, if the
  stored status differs from the fetched one, fetch once more.

#### R-M3 — `past_due` grants access with no time limit (documented only)

- **Where:** `crates/subscription-payments/src/fact.rs:69-71`; README "Billing → …
  choose cancel or mark unpaid".
- **Reasoning (not run against Stripe):** Stripe's failed-payment setting also offers
  "leave the subscription past-due". In that case Stripe keeps making a new invoice each
  period and moves `current_period_end` forward. So `access` keeps giving `Granted` and
  never asks for a refresh, without any payment. With "cancel" or "mark unpaid", access
  lasts as long as the retry schedule (up to about two months, as configured). Only the
  README prevents the bad setting.
- **Fix:** make the owner decision explicit in the API. For example, `grants_access`
  takes a policy (`PastDue::Grant { max_seconds }` or `Deny`), and the row stores
  `past_due_since` (set by the upsert when the status first becomes `past_due`).

### Low

#### R-L1 — Provenance types are a speed bump, not a proof

- **Where:** `stripe-protocol/src/topup.rs:238-274`, `checkout_check.rs:121-132`,
  `lib.rs:113-126` (`Request` fields are `pub`); `subscription-payments/src/lookup.rs:43-65`.
- **Reproduction:** reproduced. `r3`: a session JSON that the browser sent, with a matching
  `purchase_id` and amount and a fake `pi_`, credits 100 units through
  `parse_session_response` + `plan_lookup`. The marker value is guessable, and the repo is
  public. `r8`: the event's own snapshot gives a `FetchedSubscription`.
- **Impact:** free credits, or stale state, in a host that misuses the API. The docs warn
  about it.
- **Fix:** a pure crate cannot prove where bytes came from. Make it harder: an opaque
  `StripeResponse::new(raw, &Request)` that a host builds only in its transport function.
  Keep `Request` fields private, and add a lint note in the docs. State plainly in the
  README that credit from a lookup is only safe for bytes that the host's own HTTPS client
  received.

#### R-L2 — `Unsupported` is sticky; no statement clears it

- **Where:** `stripe-protocol/src/charge.rs:123`; `topup-payments/src/sql/statements.rs:92-94`, view `schema.rs:98-100`.
- **Reproduction:** reproduced (`r4`). A dispute object without `livemode` makes the
  credit 0. A later valid `won` dispute does not restore it. No contract statement sets
  `unsupported = 0`.
- **Impact:** a customer who paid loses the credit until an operator writes SQL by hand.
  The trigger needs Stripe to send an odd shape, not an attacker: only Stripe signs events,
  and the customer cannot change a charge's shape. So this is not a practical DoS, but
  there is no recovery path.
- **Fix:** ship `RESOLVE_CHARGE_REVIEW(payment_id)` (clears `unsupported`, then runs
  `SETTLE`/`RECORD_LEDGER` in one batch), and document the operator's steps.

#### R-L3 — An owned subscription with an unsupported shape drops even a cancellation (2xx)

- **Where:** `subscription-payments/src/lib.rs:90-96` (`Unsupported` → `Accept`), `fact.rs:151-162`.
- **Reproduction:** reproduced (`r9`). The fresh `canceled` fetch has quantity 2. The
  answer is `Accept`, nothing is stored, and access stays `Granted` until
  `current_period_end`.
- **Impact:** access without payment until the period ends. Only the README portal setting
  prevents it. A terminal status needs no item data.
- **Fix:** parse the status first. If it is terminal, apply it whatever the item shape.

### Note

- **R-N1 — "SQLite/Postgres natively" is not true.** The README says Postgres is untested.
  Two reasoned breaks on a literal port: (a) `credit_units * refunded_minor` on `INTEGER`
  (int4) overflows, for example 100 000 units × 50 000 refunded, so every partial refund
  gives 5xx forever. (b) Under READ COMMITTED, a refund batch and a completion batch that
  run at the same time each read the entitlement without the other's uncommitted row, and
  the refund is lost (M1 breaks again). Postgres needs SERIALIZABLE (with retry), or a
  `SELECT … FOR UPDATE` on the purchase row. Also, `CREATE VIEW IF NOT EXISTS` does not
  exist in Postgres.
- **R-N2 — Integers on D1.** Every bound value is at most `MAX_EPOCH_SECONDS` or
  `i32::MAX`, so the README's `*n as f64` is exact. The adapter has no check, so a future
  statement with a larger value would be rounded without notice. Add a
  `debug_assert!(n.abs() <= 2^53)` to the sketch.
- **R-N3 — `CustomerRequest` derives `Debug`** (`requests.rs:11`) and prints the email.
  `Request` is redacted.
- **R-N4 — Unbounded tables.** `topup_receipts`, `topup_charges`, `topup_disputes` and
  `topup_refund_failures` get rows for the payments of every application on the account.
  There is no prune statement (admitted).
- **R-N5 — One Stripe call per subscription event.** On a 429 or 5xx the handler answers
  `Retry`, and Stripe backs off for 3 days. That is correct and self-healing. A revoked or
  rotated API key makes every subscription event fail, and an endpoint that keeps failing
  can be disabled (reasoned). `access` then fails closed at the period end
  (`RefreshFirst` needs the same key). Alert on a rate of `Retry` answers.
- **R-N6 — Idempotency.** The customer key is `{app}_customer_{user_id}`. If the first
  attempt failed (for example a bad email), Stripe answers the same error for 24 h, even
  to a corrected request. Only the last Checkout attempt id is compared (L4).

## Walk-through of the README on D1, as a host developer

| Step | How a developer can go wrong | Effect | Prevented or documented |
| --- | --- | --- | --- |
| Adapter | Runs `batch.statements()` one by one (`.run()` in a loop or `Promise.all`) instead of `db.batch`. | `SETTLE` without `RECORD_LEDGER` loses the credit for good (`granted_units` moved, no ledger row). Out of order, the same. **Never a double credit.** | Documented only. Add a review query `granted_units <> SUM(ledger)` to `SELECT_REVIEW` so the loss is visible. |
| 5 / 7 Lookup | Builds the lookup from a body or session id that the browser sent. | Free credit (R-L1). | Documented only. |
| 6 Webhook | Same marker for top-ups and subscriptions. | 5xx on each subscription signup (R-M1). | Neither. |
| 6 Webhook | Mirrors the returned ledger rows into its own balance table. | A commit whose response is lost gives 5xx. The retry returns no rows, so the mirror misses a credit (a loss, not a double). | Documented ("balance = ledger sum − spent"). |
| 6 Webhook | Endpoint created on the account-default API version. | Every event `Retry`. | Documented (N1). |
| Sub 2 | Customer created at Stripe, but `insert_customer` failed. | Later events give `Ignore(UnknownCustomer)` and 200. The payer has no access, and no review signal comes. | Partly: the idempotent re-create gives the same id if the user tries again. |
| Sub 4 | Takes `now` once at the start of the request (as the example does). | Stale non-terminal state stored (R-M2). | Neither: the example does it. |
| Sub 4 | Feeds the event snapshot as the "response" to skip the API call. | M3 again (R-L1). | Documented only. |
| Sub 5 | Treats `Denied` as final. | A payer with a stale `incomplete` is locked out (R-M2). | Neither. |
| Billing settings | "Leave past-due". | Free access with no time limit (R-M3). | Documented only. |

## Gates (run on this branch)

- `cargo test --workspace --all-features`: 131 passed, 0 failed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- `cargo fmt --check`: clean.
- `cargo audit`: no advisory (196 crates).
- `cargo deny check`: advisories, bans, licences, sources ok.
- My 9 attack tests pass. Each asserts the behaviour that its finding describes.
