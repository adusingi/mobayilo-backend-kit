---
type: Review
title: "11 — Third-round security review of the payment crates"
description: Adversarial recheck of the ticket-11 changes (revision ordering, PastDuePolicy, Ignored::NotTopup, operator and prune statements) in stripe-protocol, topup-payments, subscription-payments and payments-sqlite, with reproduced findings and verdicts.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:43:06+09:00" }
---

# 11 — Third-round security review: payment crates

Scope: `crates/stripe-protocol`, `crates/topup-payments`, `crates/subscription-payments`,
`examples/payments-sqlite` on branch `feat/rust-crates-integration` (head `d26e727`).
Only the changes of [ticket 11](../tickets/11-payments-recheck-fixes.md) are attacked.
Sources: [review 04](04-payments.md), [review 09](09-payments-recheck.md). I wrote none of
this code and did not do the earlier reviews.

Method: I read every changed source file and the READMEs. I ran the gates. I wrote eight
attack tests in a copy of the workspace under the git-ignored
`target/scratch/recheck2/ws` (`examples/payments-sqlite/src/tests/attack.rs`, real
SQLite, the reference handlers and the public API). Each test asserts the behaviour that
its finding describes, and all eight pass. "Reproduced" means such a test passed.
"Reasoned" means I did not run it; where a claim depends on Stripe behaviour that I could
not run against Stripe, I say so.

## Verdicts

| Crate | Verdict |
| --- | --- |
| `stripe-protocol` | **Accept.** R-M1 is fixed; I found no way to make a real top-up ignored. |
| `topup-payments` | **Accept after fixes** (P-M1: prune plus a late lookup gives back a refunded credit). |
| `subscription-payments` | **Accept after fixes** (P-M2: the `past_due` window can start too early; P-L1, P-L2 harden the revision contract). |
| `payments-sqlite` | **Accept.** Its handler reads the revision before the fetch as required. P-L2 affects its `unsettled` hint. |

## Second-round findings

| Id | Status | Evidence |
| --- | --- | --- |
| R-M1 | **Fixed** | `topup_object.rs:35-41`, `topup.rs:158-166`. An owned session is ignored only when `mode != "payment"` or `metadata.purchase_id` is missing or null. `checkout_request` always writes both (`checkout.rs:195-234`). Session metadata is set by the host's secret-key request, so a browser cannot change it. Other shapes still give an error and `Retry`: a `purchase_id` that is empty or not a string (`Identity`), a bad state, or a bad amount. No real top-up can reach `NotTopup`. The check runs before `validate_object_mode`, so a subscription session in the other mode also gets 2xx. The author's 14-event test passes. |
| R-M2 | **Fixed, if the host reads the revision before the fetch** | `sql/upsert.rs:23-139`. I checked the rule by reasoning over every branch. (a) A row is written as settled only by an insert (no row existed at the batch), by a write that is proven newest (revision unchanged, or a terminal fetch), or by a write that is newer by the facts and keeps `unsettled` as it was. (b) A fetched state is dropped without `unsettled = 1` only when it is provably older (an earlier `current_period_start`, or a return to `incomplete`) or the same as the stored state. (c) A no-op write does not bump `revision`, so retries of the same state cannot starve a refresh. So I found no interleaving, with a correct host, that leaves a **settled** row `Denied` for a payer or `Granted` for a non-payer. Livelock: any write that nothing interleaves settles the row, and parallel refreshes of one row settle at the first commit. Endless `unsettled` needs at least two concurrent writes on every attempt, forever. That is not realistic. Two subscriptions of one customer: each has its own row and revision (`SELECT_CUSTOMER` takes the subscription id). A returning payer gets a new `sub_` id and a new row, so "terminal is final" does not lock them out. `current_period_start` moves forward for renewals, trial end, a reset billing anchor, schedule phases and backdating (reasoned from Stripe's model; flexible-mode item replacement is not modelled). Gaps: the API does not enforce the read order (P-L1); a refresh can leave the row unsettled for good (P-L2). |
| R-M3 | **Partly fixed** | The window exists, defaults to 7 days, is capped at 31 (`access.rs:60-97`), and holds through "leave past-due" (author's test passes). But it starts at `current_period_start`, not at the failure, so a failure in the middle of a period gets little or no grace (P-M2). The start also depends on the previous **stored** status, so a missed state moves it either way (P-M2, case b). `Deny` is correct: `past_due` gives `Denied` (`RefreshFirst` only when `past_due_since` is NULL, which a later write repairs). `unpaid`, `incomplete` and `paused` give `Denied`; `incomplete_expired` is terminal and gives `Denied`. |
| R-L1 | **Partly fixed (documented)** | Renamed parsers and precise docs (`stripe-protocol/src/lookup.rs:53-68`, `subscription-payments/src/lookup.rs:42-58`). `Request` fields stay `pub`, so the risk is the same as before, only clearer. |
| R-L2 | **Fixed, one gap** | `review.rs:16-77`. A second release changes nothing: `WHERE unsupported <> 0`, and `SETTLE` is a no-op once `granted_units = entitled` (reproduced in `t2`). `refunded_minor` never goes down. Gap: a hold caused by an unsupported **dispute** is released with no record of that dispute (P-L3). |
| R-L3 | **Fixed** | `fact.rs:166-172`: a terminal status uses the first item whatever its shape. Edge (reasoned): a terminal subscription with an **empty** `items.data` is still `Unsupported` → `Accept` → dropped. I do not know of a Stripe answer with that shape. |

## New findings

### Medium

#### P-M1 — Prune deletes a refund that waits for its purchase; a later lookup credits in full

- **Where:** `crates/topup-payments/src/sql/prune.rs:22-32` (`PRUNE_FOREIGN_CHARGES`,
  `PRUNE_FOREIGN_DISPUTES`: "no purchase holds this PaymentIntent"), together with
  `plan.rs:81-93` (`plan_lookup` has no age limit) and README step 7 (the success page
  may do a server-side lookup at any time).
- **Reproduction:** reproduced (`t1`). The creation answer binds `cs_1` (no PaymentIntent
  yet). The completion event is not processed. A full `charge.refunded` for `pi_1` is
  stored by PaymentIntent, as M1 intends. Then `sql::prune(NOW + 31 days, PRUNE_MIN_AGE_SECONDS)`
  runs. Then a lookup returns the paid session. The balance is **100 units** (the full
  credit), and `SELECT_REVIEW` returns no row. With no prune, the same steps give 0.
- **Precondition (reasoned):** the completion is not bound within 30 days. Stripe's own
  retries end after 3 days, so a retry alone cannot do this; this is the reason the
  30-day minimum looks safe. But the binding can come much later from a **lookup**: the
  customer reloads the success URL (`?session_id=cs_…`, the customer chooses when), or
  an operator reconciles. This happens when the completion delivery failed (endpoint down
  or disabled for more than 3 days, a deploy bug) while the refund event was received,
  for example after the endpoint was fixed. Then the operator refunds a customer who
  complains "I paid and got nothing". Disputes are the same, but they usually come after
  the binding.
- **Impact:** a refunded payment keeps its full credit, with no review signal. The README
  says "No credit kept after a refund" and "never … a row of an own payment"; at prune
  time the crate cannot know that the payment is its own.
- **Fix:** keep the charge, dispute and refund-failure rows while an own purchase could
  still bind them. For example, add `AND NOT EXISTS (SELECT 1 FROM topup_purchases p
  WHERE p.payment_id IS NULL AND p.state IN ('pending', 'reconcile') AND p.created_at <=
  <row>.updated_at)` to each `PRUNE_FOREIGN_*`. Also, or instead, make `APPLY_SESSION`
  flag for review (and not credit) a paid fact that binds a PaymentIntent for the first
  time more than `PRUNE_MIN_AGE_SECONDS` after `created_at`. Add `t1` as the test.

#### P-M2 — The `past_due` window starts at the period start, not at the failed payment

- **Where:** `crates/subscription-payments/src/sql/upsert.rs:110-111` and `:119-124`
  (`past_due_since = current_period_start` of the first `past_due` state);
  `access.rs:114-116`. The ticket's residual risk says "at most about an hour earlier".
- **Reproduction:** crate side reproduced (`t3`, `t8`). Stripe side reasoned from
  Stripe's documented behaviour, not run against Stripe.
  - `t3`: `active` then `past_due` in the **same** period. On day 25 of the period,
    `access` gives **`Denied`** one minute after the failure with the default policy.
    With the maximum `Grace { days: 31 }`, the customer gets 6 days, not 31. This state
    occurs (reasoned) when a mid-period invoice fails. For example, an upgrade with
    `proration_behavior=always_invoice` and the default `payment_behavior=allow_incomplete`:
    Stripe documents that this moves the subscription to `past_due` if the payment fails,
    and the period is unchanged. It also occurs with `collection_method=send_invoice`:
    the status becomes `past_due` only after `days_until_due`, so a 7-day window is
    already over.
  - `t8` (a): `past_due` in period 1 is stored, the recovery of period 1 is never stored,
    and period 2 fails. The window counts from period 1: no grace in period 2.
  - `t8` (b): the first failure (period 1) is never stored, and period 2 is `past_due`.
    A new window opens: 7 more days without a payment since period 1.
- **Impact:** a customer who paid the current period and whose upgrade or invoice payment
  failed once loses access at once. This is the result that the owner decision ("an
  immediate cut punishes a customer whose card failed once") rules out. The row is
  settled, so `access` answers `Denied`, not `RefreshFirst`. Case (b) is a small revenue
  leak.
- **Fix:** take the window start from a Stripe fact of the failure, not from the period.
  For example, fetch with `expand[]=latest_invoice` and use the `created` or
  `status_transitions.finalized_at` of the latest invoice while the status is `past_due`.
  Or store `max(current_period_start, first time this row was seen past_due)` (host time
  is acceptable for a window start, because it orders nothing). Change the outcome text
  of ticket 11, because the "about an hour" claim is false.

### Low

#### P-L1 — The revision is a free `i64`; the API does not make the host read it before the fetch

- **Where:** `crates/subscription-payments/src/lifecycle.rs:10-23` (`CustomerBinding::revision`
  is `pub`), `:114` (only `< 0` is refused); `lookup.rs:35-40` (the lookup request does not
  depend on the binding).
- **Reproduction:** reproduced, two cases.
  - `t4`: the host reads the revision **after** the fetch (natural code: "fetch, then
    load from the database and write"). A slow delivery that fetched `past_due` commits
    after the recovery to `active` of the same period. The row ends `past_due`, **settled**,
    and the payer is `Denied` after 7 days.
  - `t5`: the host passes `revision: 0` (never reads it). No write is ever proven, so the
    row stays `unsettled` with the old `past_due`. `access` gives `RefreshFirst` for good,
    and a refresh with 0 does not settle it.
- **Impact:** the R-M2 guarantee depends on a rule of the README only. The reference
  handler follows it. With the misuse in `t4`, a paying customer is denied, settled.
- **Fix:** bind the read to the request. `subscription_lookup_request(&binding)` returns
  an opaque `PendingLookup` (subscription id, customer, revision). The parsers take it,
  and `FetchedSubscription` carries the revision, so `decide_*` does not take it
  separately. Also put `subscription_id` in `CustomerBinding` and check it against the
  fresh fact: today, a revision read for another subscription of the same customer is
  accepted.

#### P-L2 — An unsettled row can stay unsettled for good; the handler reports it as settled

- **Where:** `crates/subscription-payments/src/lifecycle.rs:131-133` (`UnknownPrice` →
  `Ignore`), `lib.rs:94-99` (`Unsupported` → `Accept`);
  `examples/payments-sqlite/src/subscription.rs:58-86` (`unsettled` is read only from
  `RETURNING`); README step 5 ("then check again" does not say what happens when the
  answer is still `RefreshFirst`).
- **Reproduction:** reproduced (`t6`). An undecided write leaves the row unsettled. The
  refresh then sees a price that is not in `known_prices`. It answers `Accept` with
  `unsettled: false`, but the row is still unsettled, and `access` gives `RefreshFirst`.
  This holds for every later refresh. The same applies to a refresh that gets `Review`
  or `Unsupported` (reasoned). A refresh that an in-flight delivery interleaves, and that
  fetched the stored state, writes nothing and also reports `unsettled: false`
  (reasoned).
- **Impact:** the user sees "temporary error" for good (README), or the host denies or
  grants by its own guess. Each request of that user makes a Stripe call, and the Stripe
  rate limit applies to the whole account.
- **Fix:** when `decide_refresh` gives `Ignore` or `Review`, or the parse gives
  `Unsupported`, return a distinct outcome ("cannot settle: operator"). Document a
  final answer for that case. Make the handler report `unsettled` from a read of the row,
  not from `RETURNING`.

#### P-L3 — Releasing a hold restores credit while the unreadable dispute that caused it is open

- **Where:** `crates/topup-payments/src/sql/review.rs:47-51`. The doc says "an open or lost
  dispute still withholds the credit", but an unsupported dispute object is never written
  to `topup_disputes` (`plan.rs:219-225`). `ChargeReview` has no dispute field.
- **Reproduction:** reproduced (`t2`). After an open dispute without `livemode`,
  `release_charge_hold` restores **100 units**, and no dispute row exists.
- **Impact:** credits can be spent while the dispute is open. A later readable event of
  the dispute takes them back, and the balance can go negative. The operator must know to
  wait for the dispute.
- **Fix:** take the dispute state in `ChargeReview` (`dispute: Option<(id, status, amount)>`)
  and write it with `UPSERT_DISPUTE` in the same batch. Or refuse a release while the
  latest unsupported event was a dispute event.

### Note

- **P-N1 — `Statement` `Debug` prints the stored Checkout body.** `insert_purchase` binds
  `request_body` as `Value::Text` (`plan.rs:246`). `Statement` derives `Debug`
  (`stripe-protocol/src/sql.rs:57`), and `Value` says "never a secret and never an email".
  But the body holds the host's free `metadata` (`checkout.rs:225-234`), and
  `Request`'s own `Debug` hides that body because "it can hold a customer email".
  Redact `Text` values over some length, or the `request_body` parameter.
- **P-N2 — The schema change has no migration.** `CREATE TABLE IF NOT EXISTS` does not add
  `current_period_start`, `revision`, `unsettled` or `past_due_since` to an existing table.
  On a database from ticket 09, every `UPSERT_SUBSCRIPTION` fails, so every subscription
  event gets 5xx. The CHANGELOG says to recreate a test database, and the crate is
  unreleased. Keep a numbered migration from now on.
- **P-N3 — `safe_for_d1`** (`sql.rs:82-87`): ±(2^53−1) is accepted; 2^53, −2^53,
  `i64::MIN` and `i64::MAX` are refused (reproduced, `t7`). This is correct and
  conservative. The `revision` that D1 returns stays far below 2^53.
- **P-N4 — The ordering tests are honest, with gaps.** The fetch reads Stripe's state when
  it runs (`ordering.rs:69-76`), and the binding is read at `Start`, before the fetch. Not
  covered: `cancel_at_period_end` and price changes (both fixed in `object()`), a terminal
  state in the timeline, a refresh that interleaves with deliveries, two subscriptions,
  and the misuse of P-L1. The two-period test samples 1,500 of about 33 million schedules
  and checks only the end invariants. Cancellation plus reactivation in one period is a
  same-period change, so it becomes `unsettled` (reasoned), and access does not read it.
- **P-N5 — Prune of subscriptions and receipts is safe.** `PRUNE_SUBSCRIPTIONS` deletes
  only terminal rows. A late fetch can only insert the same terminal state again. Receipt
  prune keeps the review rows, and exactly-once does not use receipts. A Stripe retry
  after a prune credits nothing (the author's test, and my reading of `SETTLE`).

## Walk-through of the READMEs on D1, read literally

| Step | How a reasonable developer goes wrong | Effect | Prevented by the API? |
| --- | --- | --- | --- |
| Top-up 7 + 10 | Server-side lookup on the success page, plus the daily prune. | A refunded payment is credited in full after 30 days (P-M1). | No. |
| Top-up 9 | Releases a hold after a dispute shape error. | Credit while the dispute is open (P-L3). | No. |
| Top-up 6 | Same marker for both crates. | 2xx now (R-M1 fixed). | Yes. |
| Sub 4 | Fetches first, then loads the customer row and revision. | A stale state is settled, and a payer is `Denied` (P-L1, `t4`). | No (README only). |
| Sub 4 | Hard-codes `revision: 0`, or reads it for another subscription. | `RefreshFirst` for good, or a wrong proof (P-L1). | No. |
| Sub 4 | Trusts `unsettled` from the batch result only. | Misses a row that is still unsettled (P-L2). | No. |
| Sub 5 | Loops "refresh while `RefreshFirst`". | Endless Stripe calls for an unknown price, `Unsupported` or `Review` (P-L2). | No; the README gives no final answer. |
| Billing | Upgrades with `always_invoice`, or uses `send_invoice`. | A payer is cut off at the first failure (P-M2). | No. |
| Sub 1 | Applies the new `SCHEMA` to the ticket-09 database. | 5xx on every subscription event (P-N2). | No. |

Double credit: I found no path. Every credit still goes through `SETTLE` and the
`(purchase_id, seq)` key. A repeated release and a retry after a prune add nothing.

## Gates (run on `feat/rust-crates-integration`, `d26e727`)

- `cargo test --workspace --all-features`: 187 passed, 0 failed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- `cargo fmt --check`: clean.
- `cargo audit`: no advisory (196 crates).
- `cargo deny check`: advisories, bans, licences and sources ok.
- My 8 attack tests (`target/scratch/recheck2/ws/examples/payments-sqlite/src/tests/attack.rs`)
  pass. Each asserts the behaviour that its finding describes.

## Residual risks an owner accepts by shipping as is

1. A refund that is stored before its purchase binds, and that is pruned, is lost if the
   purchase is bound later by a lookup (P-M1).
2. A `past_due` that starts in the middle of a period gets little or no grace, and a
   missed state can move the window either way (P-M2).
3. Correct ordering depends on the host reading the revision before the fetch; nothing in
   the types enforces it (P-L1).
4. A row can stay `unsettled` for good after a refresh that is ignored or unsupported. The
   README gives no final answer for that case, and each check costs a Stripe call (P-L2).
5. A released hold ignores an unreadable dispute (P-L3).
6. Admitted by the author and unchanged: a stale answer from Stripe's API is not modelled.
   About 16% of the tested two-state same-period schedules end `unsettled` and need one
   more Stripe call. Provenance of the "own Stripe call" bytes cannot be proven (R-L1).
   An owned `payment`-mode top-up session that cannot be read still gets 5xx.
   PostgreSQL is not supported.
