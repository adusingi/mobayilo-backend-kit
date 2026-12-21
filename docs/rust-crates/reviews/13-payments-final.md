---
type: Review
title: "13 — Final acceptance review of the payment crates"
description: Independent, adversarial acceptance review of the ticket-13 changes (past_due window at the database clock, held rows, opaque binding chain, receipt-only prune, stored disputes) in stripe-protocol, topup-payments, subscription-payments and payments-sqlite, with reproduced findings, mutation results and verdicts.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T07:23:47+09:00" }
---

# 13 — Final acceptance review: payment crates

Scope: `crates/stripe-protocol`, `crates/topup-payments`, `crates/subscription-payments`,
`examples/payments-sqlite` on branch `feat/rust-crates-integration` (head `b394e47`).
I attack only what [ticket 13](../tickets/13-payments-hardening.md) changed. Sources:
[review 11](11-payments-recheck-2.md), [decisions](../decisions.md) N6–N9 (owner
decisions, not re-argued). I wrote none of this code and did none of the earlier reviews.

Method: I read every changed source file and the three READMEs. I ran the gates. I wrote
7 attack tests in a copy of the workspace under the git-ignored
`target/scratch/pay-final/ws` (`examples/payments-sqlite/src/tests/attack_final.rs`, real
SQLite, the reference handlers and the public API). Each test asserts the behaviour that
its finding describes, and all 7 pass. I ran 20 SQL and code mutations
(`target/scratch/pay-final/scripts/mutate.py`) against the four packages' tests.
"Reproduced" means such a test passed. "Reasoned" means I did not run it. Where a claim
depends on Stripe behaviour that I could not run against Stripe, I say so.

## Verdicts

| Crate | Verdict |
| --- | --- |
| `stripe-protocol` | **Accept.** `UnsupportedDispute` and the redacted `Debug` are correct. |
| `topup-payments` | **Accept.** P-M1 and P-L3 are fixed. F5 (Low) and F6 (Note) are recommended, not blocking. |
| `subscription-payments` | **Accept after fixes.** F1 (Medium): a Stripe error answer to a refresh holds the row. Then a payer is denied, or a non-payer is granted, until the next write. |
| `payments-sqlite` | **Accept after fixes.** Its `refresh_subscription` passes every HTTP body to `decide_refresh`, so it has F1. |

The "Risks you accept" lists are **not complete** (see the last section).

## Status of the findings of review 11

| Id | Status | Evidence |
| --- | --- | --- |
| P-M1 | **Fixed** | `prune.rs:22-41`: only `topup_receipts` is deleted. The receipts are audit only. No guard reads them (`SETTLE`, `APPLY_SESSION` and the view use purchase, charge and dispute rows). A replay is refused outside the 300 s signature window (`stripe-protocol/src/lib.rs:41`). Inside it, every statement is idempotent. Late refunds and disputes months later: `UPSERT_REFUND` takes the max, a dispute row is new or moves from `open` only. Mutation M9 (prune also deletes `topup_charges`) is caught by `p_m1_an_unbound_refund_survives_prune_and_withholds_a_late_lookup`. The growth of refund and dispute rows is stated (README "Storage grows"). |
| P-M2 | **Fixed as N7 states** | `upsert.rs:120` (insert), `:136-139` (update). The start is the database clock of the first stored `past_due`. `coalesce` keeps it through every non-paying state. Only a stored `active`/`trialing` clears it. Undecided and older writes do not touch it. `past_due → unpaid → past_due` keeps the window (test exists; mutations M12 and M13 are caught). A second subscription, or cancel plus a new one, has its own row. The new row needs a paid first invoice, or a trial, which `plan_checkout` gates per user. A customer cannot set `trialing` again: only the secret key changes `trial_end` (reasoned). Residual risks: F2 and F3. |
| P-L1 | **Fixed for the crate's requests; residual as stated** | `binding.rs:20-179`, `lookup.rs:13-63`. The `compile_fail` doctests fail for the right reasons: I compiled each snippet and got E0451 (private fields of `CustomerBinding`), E0308 (`&str` is not a `CustomerBinding`) and E0451 (`FetchedSubscription`). A binding cannot be reused across subscriptions: `decide_lifecycle` checks it against the event (`lifecycle.rs:69-74`), and `read_answer` checks it against the fact (`lookup.rs:76-81`). A clone or an old binding only gives an older revision, which is the safe side. Residual (F4, reproduced): `Request` has `pub` fields. A host that fetches with a request it built itself, then reads the binding, settles a stale state. The ticket admits this. |
| P-L2 | **Fixed, with a new issue** | `refresh.rs:55-70`, `hold.rs`, `access.rs:121-132`. An ignored refresh now holds the row, and `access` stops asking. `unsettled`/`held` come from `SELECT_SETTLEMENT` in the same batch (`sql/mod.rs:119-126`). Mutations M16 and M17 are caught. But an HTTP error answer of Stripe is also "unreadable" and holds the row (F1). An `Err` refresh does not keep the "one Stripe call per write" bound (F7). |
| P-L3 | **Fixed** | `plan.rs:226-252`, `review.rs:33-38`. An unreadable dispute is stored `open` (with its id, or `unknown_<event id>`). Retries of the same event are idempotent. The release is refused while a dispute is open (mutation M7 is caught by two tests). NULL currency and amount are safe: the view does not read them, `MARK_UNSUPPORTED` makes `c.currency IS NULL` → 0, and a later `UPSERT_REFUND` keeps `unsupported = 1` (NULL compare). I found no double credit through signed event orders. New: F5 (operator close is final) and F6. |
| P-N1 | **Fixed** | `stripe-protocol/src/sql.rs:46-54`: `Value` prints `Text(n bytes)` / `Integer(..)`, and `Statement` derives `Debug` over it. `SubscriptionBatch` and `Batch` derive `Debug` over `Statement`. |

## New findings

### Medium

#### F1 — A Stripe error answer to a refresh holds the row: a payer is denied, or a non-payer granted, until the next write

- **Where:** `crates/subscription-payments/src/refresh.rs:62-63` (any inner
  `read_answer` error becomes `Hold(Unreadable)`); `lookup.rs:73-74` (a body without the
  marker is an inner error); `access.rs:121-132` (a held row is judged by its stored
  state, and `RefreshFirst` becomes `Denied`); `examples/payments-sqlite/src/subscription.rs:115`,
  `:185` (`fetch` returns the body of every HTTP answer, `None` only on a transport
  failure); README step 5 (`README.md:123`: "If the refresh fails (`Err`, or the
  transport)"; nothing says to check the HTTP status).
- **Reproduction:** reproduced, two cases.
  - `f1_a_stripe_error_body_holds_the_row_and_denies_a_payer`: the stored `active`
    period ended 5 days ago (the renewal event was lost), so `access` gives
    `RefreshFirst`. The refresh gets `429 {"error":{"type":"rate_limit_error",..}}`.
    The result is `Hold(Unreadable)` and `held = true`. Then `access` gives **`Denied`**,
    now and 20 days later, and never `RefreshFirst` again. Stripe's state is `active`.
  - `f1_a_held_unsettled_row_grants_the_stale_state`: delivery A fetches `unpaid` (same
    period). Delivery B (`active`, cancel at period end) commits while A is in flight.
    A is undecided, so the row keeps `active` with `unsettled = 1`. The refresh gets the
    same 429 and holds the row. `access` then gives **`Granted`** until the stored period
    ends (19 more days), although Stripe says `unpaid`.
- **Impact:** a routine error answer turns into a hold that lasts until the next write
  of the row. Examples: a 429 under load, a 5xx `api_error`, a 401 after a key rotation,
  or a 404 in the wrong mode. For a lost renewal, the next write is normally the next
  renewal event, about one month away. In that time a paying customer is denied. The
  other direction grants a non-payer for up to one period. Before ticket 13 both cases
  gave `RefreshFirst` (a temporary error). Each held row also sends an operator alert,
  so an outage floods the operator with false holds.
- **Fix:** an answer that is not a subscription object (for example a top-level
  `error`, or `object != "subscription"`) is the outer `Err` (retry later), not `Hold`.
  Better still, `decide_refresh` and `parse_subscription_from_own_stripe_call` take the
  HTTP status and refuse anything but 2xx with `Err`. In README steps 4 and 5, say "a
  non-2xx answer is a failure". In the example, make `fetch` return `None` for a
  non-2xx status. Keep `Hold` for a 2xx subscription that cannot be stored. Add both
  tests.

### Low

#### F2 — A lost recovery denies a payer for the rest of the period; access never asks for a refresh

- **Where:** `crates/subscription-payments/src/access.rs:139-146`: `past_due` outside the
  window gives `grants = false`, so `Denied`, also after `current_period_end + grace`.
  README "Risks you accept" (`README.md:150-153`) names only "the next renewal fails too".
- **Reproduction:** reproduced (`f2_a_lost_recovery_denies_a_payer_with_no_refresh`).
  `past_due` is stored, and the recovery to `active` is never stored (endpoint down for
  more than Stripe's 3 days of retries, or a deploy bug that answered 2xx). `access` is
  `Denied` 8 days and 40 days after the failure, never `RefreshFirst`.
- **Impact:** a customer who paid is cut off until the next write. That write is the
  next renewal's `customer.subscription.updated` (reasoned), up to one month later. If
  that event is also lost, the cut lasts until a later write, and when the next failure
  comes it is immediate (stated). A support "I paid" has no API path except a refresh
  that the host must call itself.
- **Fix:** answer `RefreshFirst` for a `past_due` row whose window ended **and** whose
  stored period ended (one Stripe call per period, as for `active`). Also add to the
  risk list: "a lost recovery keeps a payer denied until the next write; refresh on a
  support request".

#### F5 — An operator's dispute close is final, also against a later readable Stripe `lost`

- **Where:** `crates/topup-payments/src/sql/review.rs:45-46` (`RESOLVE_DISPUTE` sets a
  closed state), `statements.rs:102-109` (`UPSERT_DISPUTE`: a closed row never changes).
- **Reproduction:** reproduced (`f5_an_operator_close_is_final_against_a_later_stripe_loss`).
  An unreadable `charge.dispute.created` for `dp_1` is stored `open`. The operator
  resolves `dp_1` as `Won` and releases the hold: 100 units. Then Stripe's readable
  `charge.dispute.closed` with `lost` arrives. The balance stays **100 units**.
- **Precondition:** the operator closes a dispute before Stripe closes it (a misread
  `under_review`, or the case of an inquiry that escalates; reasoned). The README asks
  the operator to read the closed state, so this needs an operator error. But the crate
  then ignores the one fact that would correct it.
- **Impact:** the merchant loses the money of the dispute, and the customer keeps the
  credits. No review row shows it.
- **Fix:** let a readable Stripe event override an operator's close (store the operator
  close with a marker, for example `x_operator = 1`, and let `UPSERT_DISPUTE` move a
  row that carries it), or allow `resolve_dispute` only for `unknown_…` ids. Readable
  events of a real `dp_` id then close it. State it in the README.

#### F7 — Test gaps found by mutation

Mutations of the main guards (each run on the four packages' tests; all restored):

| Mutation | Result |
| --- | --- |
| M2 `SETTLE` delta = whole entitlement / M3 `SETTLE` no-op guard removed | caught (10 / 3 tests) |
| M4 refunded amount can go down | caught (1) |
| M6 open dispute does not withhold / M8 closed dispute can reopen | caught (2 / 1) |
| M7 release ignores open disputes / M9 prune deletes charge rows | caught (2 / 2) |
| M10 revision check always proves / M11 same period counts as newer / M19 undecided is settled | caught (9 / 8 / 8) |
| M12 window restarts / M13 any non-`past_due` clears / M14 terminal not final | caught (1 / 1 / 3) |
| M16 a write keeps `held` / M17 held row asks for refresh / M18 binding accepts another row | caught (1 / 1 / 2) |
| **M15 `HOLD_SUBSCRIPTION` ignores the revision** (`hold.rs:14`) | **survives** |
| **M5 refund share rounded for the customer** (`schema.rs` view) | **survives** (all test refunds are multiples of 5 minor units) |
| **M20 upsert allows another user/customer** (`upsert.rs`) | **survives** (`decide` returns `Mismatch` first; the SQL guard is untested) |
| **M1 no "other purchase holds the PaymentIntent"** (`statements.rs:17`) | **survives** (the `UNIQUE(payment_id)` constraint fails the batch instead; no test covers that order) |

- **Impact:** M15 guards the P-L2 change. Without it, a slow refresh holds a row that a
  newer write has just made unsettled, and `access` then reads the stale state. No test
  would see that regression. M5 is a leak of at most 1 unit per refund.
- **Fix:** add a test where a write commits between the refresh's read and its `Hold`
  batch, and assert `held = 0, unsettled = 1`. Add a refund of 1 minor unit (expect 99
  units). Add an SQL-level test of the user/customer guard, and a test of two purchases
  that name one PaymentIntent.

### Note

- **F3 — Any stored `active` clears the window (reasoned, not run against Stripe).**
  `upsert.rs:136-137`. This is N7 as written. If Stripe reports `active` without having
  collected the failed invoice, the next failure starts a new window. Examples: a newer
  invoice with a total of 0 paid while an older one is still open, or `send_invoice`
  collection. I did not verify against Stripe that a `past_due` subscription can become
  `active` in this way. A customer can reach it only through the portal settings that
  the host enables. Crate side: `f3_any_stored_active_clears_the_window`.
- **F4 — P-L1 residual (reproduced, `f4_…`).** A host can build
  `stripe_protocol::Request { path: "/v1/subscriptions/sub_1", .. }` itself, fetch, then
  read the binding and call `decide_refresh(&pending, &stale_body, ..)`. The stale
  `past_due` is then stored **settled**. The ticket admits this ("parse a body against a
  request it did not send"). The README states "the types allow no other order"
  (`README.md` "Ordered by facts"), which is too strong. Say "with the crate's request".
- **F6 — `SELECT_REVIEW` does not list disputes (reproduced, `f6_…`).** Its doc
  (`statements.rs:150`) says "open or lost disputes", but the SQL reads no
  `topup_disputes` row. A readable dispute that arrives before the binding withholds the
  whole credit, and no review row shows it. `FLAG_PAYMENT` had no row to flag. This was
  already there before ticket 13 (`ce35674`). Add `OR EXISTS (… topup_disputes … status
  IN ('open','lost'))`, or fix the doc.
- **F7b — "At most one Stripe call per write" does not hold for `Err`.** A cut-off or
  non-JSON body (for example an HTML 502 page) gives `Err` and writes nothing. The row
  stays `RefreshFirst`, and the README tells the host to try "on a later request". So
  without a throttle of its own, the host makes one call per access check. State the
  bound as "per write, or per failed attempt", or keep a per-row back-off.
- **F8 — Two clocks.** `past_due_since` is the database clock (`upsert.rs:120`).
  `access(.., now, ..)` compares it with the host's `now`. On D1 plus Workers they are
  close. A host that passes a fixed or skewed `now` (tests, a replay tool) moves the
  window. The README should say that `now` must be the wall clock.
- **F9 — `compile_fail` doctests do not pin the error code.** They fail for the right
  reason today (E0451, E0308, E0451). Write `compile_fail,E0451` (and `E0308`), so
  that a future break for another reason does not pass silently.
- **Batch order and atomicity (item 6): no finding.** Write, `SELECT_SETTLEMENT`, live
  subscriptions run in one D1 `batch`, so the flags are read in the same unit as the
  write. A `Hold` that does not apply (revision changed) still reads the true flags.
  `revision` and `past_due_since` stay far below 2^53.

## Walk-through of the READMEs as a D1 host developer

| Step | How a reasonable developer goes wrong | Effect | In "Risks you accept"? |
| --- | --- | --- | --- |
| Sub 5 | Passes a 429/5xx/401 JSON body to `decide_refresh` (the README only says "transport"). | Row held: payer denied or non-payer granted until the next write (F1). | No. |
| Sub 5 | Refreshes on every `RefreshFirst` after an `Err`. | One Stripe call per access check (F7b). | No. |
| Sub access | Trusts `Denied` for a `past_due` row whose recovery was lost. | Payer cut off for up to a period (F2). | Partly (only "the next renewal fails too"). |
| Sub 4 | Builds its own GET and reads the binding after it. | Stale state settled (F4). | Yes ("the bytes of your own call" only); the guarantee text says the types allow no other order. |
| Top-up 9 | Closes a dispute as `won` before Stripe does. | A later `lost` is ignored; credit kept (F5). | No. |
| Top-up 9 | Relies on `SELECT_REVIEW` to see disputes. | A dispute before the binding is invisible (F6). | No. |
| Top-up 10 | Daily prune. | Receipts only; safe (P-M1 fixed). | Growth stated. |

Double credit: I found no path. Every credit still goes through `SETTLE` and the
`(purchase_id, seq)` key, and the mutations of those guards are caught.

## Gates (run on `feat/rust-crates-integration`, `b394e47`)

- `cargo test --workspace --all-features`: 226 passed, 0 failed (unit, integration and doc tests).
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- `cargo fmt --check`: clean.
- `cargo audit`: exit 0, no advisory (196 crates).
- `cargo deny check`: advisories, bans, licences and sources ok.
- My 7 attack tests (`target/scratch/pay-final/ws/examples/payments-sqlite/src/tests/attack_final.rs`) pass.

## Are the "Risks you accept" lists complete?

No. Add these items, or fix the causes:

1. `subscription-payments`: until F1 is fixed, a Stripe error answer to a refresh holds
   the row. Also, a held row that was unsettled can **grant** on its stale state, not
   only deny an ended period.
2. `subscription-payments`: a lost recovery keeps a payer denied until the next write (F2).
3. `subscription-payments`: a failed refresh (`Err`) costs a Stripe call on each check
   unless the host throttles (F7b). `now` must be the wall clock (F8).
4. `subscription-payments`: change the guarantee "the types allow no other order" to
   "with the crate's own request" (F4).
5. `topup-payments`: an operator's dispute close is final, also against Stripe's later
   result (F5). `SELECT_REVIEW` does not list disputes (F6).

The `stripe-protocol` list is complete for its scope.
