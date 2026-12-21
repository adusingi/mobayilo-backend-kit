---
type: Review
title: "04 — Security review: stripe-protocol, topup-payments, subscription-payments"
description: Independent adversarial review of the three Stripe payment crates on feat/rust-crates-integration, with verdicts, reproduced findings and the checks that passed.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:43:47+09:00" }
---

# 04 — Security review: payment crates

Part of [ticket 04](../tickets/04-security-review.md). Scope: `crates/stripe-protocol`,
`crates/topup-payments`, `crates/subscription-payments` on branch
`feat/rust-crates-integration`. The reviewer wrote none of this code.

Method: I read all source files. I wrote throwaway tests in a separate crate outside the
repository (path dependencies on the three crates). The tests signed real payloads with
HMAC-SHA256 and called only the public API. "Reproduced" below means such a test ran and
showed the behaviour. "Reasoned" means I did not run it.

## Verdicts

| Crate | Verdict |
| --- | --- |
| `stripe-protocol` | **Accept after fixes** (M2, M4, N1). The signature core is correct. |
| `topup-payments` | **Accept after fixes** (H1, M1). |
| `subscription-payments` | **Accept after fixes**, but the fixes change the API (H2, M3). Do not integrate it before that. |

## Findings

### High

#### H1 — Exactly-once credit depends only on a host-written adapter; `decide` returns `Credit` for every paid fact

- **Where:** `crates/topup-payments/src/decision.rs:114-197` (`decide`, the `(_, SessionState::Paid) => Effect::Credit` arm at :191); `crates/topup-payments/src/store.rs:5-28` (`AtomicStore` contract).
- **What is wrong:** `decide` is computed from a purchase snapshot that the host read before
  its transaction. It returns `Effect::Credit` for every paid fact while that snapshot is not
  `Paid`. Three different inputs for one payment each produce `Credit`: a Stripe retry of the
  same event, a second event (`checkout.session.completed` and then
  `checkout.session.async_payment_succeeded`), and an authenticated lookup
  (`lookup_<digest>` receipt id, a new id for each response body). Receipt deduplication
  stops only the first case. The other two have different receipt ids. Only a conditional
  state transition inside the store stops a double credit. That rule is documented in the
  `AtomicStore` doc comment, but nothing enforces it. The repository has no reference
  adapter (the "Python SQLite reference adapter" in the example's doc comment is not in this
  repository). On D1 there are no interactive transactions. Each host must write the
  "at most once" rule as conditional SQL inside one `batch()`. A plain
  `UPDATE ... SET state='paid'` plus `INSERT INTO credits` in a batch gives a double credit
  under concurrent delivery. Stripe does deliver events concurrently.
- **Proof:** reproduced. `two_distinct_paid_facts_from_one_snapshot_both_credit`: a webhook
  and a lookup for the same paid session, decided against the same `Pending` row, both give
  `Credit { product_code: "pack_500" }` with different receipt ids. The same webhook decided
  a second time also gives `Credit`.
  Signature verification accepts the same header and body again at `now + 299`, so replay
  inside the window is possible too (reproduced in `signature_parsing_edges`).
- **Impact:** credits granted twice per payment (money loss for every app that writes its
  adapter in the obvious way).
- **Fix:** make the "at most once" rule part of the contract that the crate checks. For example,
  `Effect::Credit` carries an `expected_from_state` and a `grant_key = purchase_id`. Ship a
  D1 and a SQLite adapter (or their exact SQL) with
  `UPDATE purchases SET state='paid' WHERE purchase_id=? AND state<>'paid'` and the grant
  `INSERT ... SELECT ... WHERE changes()=1` (or a `UNIQUE(purchase_id)` on the grant table).
  Add a concurrency test kit that every adapter must pass: two `Credit` decisions applied at
  the same time give one grant.

#### H2 — Subscription webhooks need the expected identity before verification, and foreign events are hard errors

- **Where:** `crates/subscription-payments/src/lifecycle.rs:51-90` (`verify_lifecycle_event` takes `ExpectedSubscription`); `crates/subscription-payments/src/fact.rs:177-183` (mismatch gives `InvalidProviderFact`).
- **What is wrong:** (a) The host must give `customer_id`, `user_id` and `price_id` before it
  calls the verifier. It can get them only from the body. So the natural integration parses the
  unverified body to find the customer. The correct way (call
  `stripe_protocol::verify_envelope`, read the object, look up the user, then verify again)
  is not documented. (b) A subscription event for a customer or price that is not the expected
  one returns `Err(InvalidProviderFact)`. That is the same error as a malformed object. It is
  not an inert result. A webhook endpoint receives the events of the whole Stripe account. On
  a shared account (the stated plan: all future apps), every subscription event of another
  app fails. The same happens after a plan switch in the Billing Portal, or when the owner moves
  subscribers to a new price id. A host that returns non-2xx on error makes Stripe retry for up
  to 3 days. Stripe then disables an endpoint that keeps failing (reasoned from Stripe's
  documented behaviour). After that, no `customer.subscription.deleted` arrives. Nothing in the
  crate ends access at `current_period_end`, so canceled users keep access. A host that
  returns 2xx on every error hides real faults.
- **Proof:** reproduced (`foreign_or_changed_price_events_are_hard_errors`): another
  customer's event gives `InvalidProviderFact`, and the same customer on `price_pro_v2` gives
  `InvalidProviderFact`. Endpoint disabling is reasoned.
- **Impact:** lost cancellations (access without payment), or hidden faults. Also a
  parse-before-verify pattern in every host.
- **Fix:** split the API: `verify_lifecycle_event(raw, header, secrets, now)` returns the
  verified event with the unvalidated customer and subscription ids. Then
  `bind(event, expected)` returns `Foreign` (inert, record only) for an unknown customer or
  `user_id`, `PriceChanged` as its own outcome, and an error only for malformed data. Write a
  subscription ownership marker (`subscription_data[metadata][<owner key>]`) as top-ups do, and
  check it first. Document that access must also end at `current_period_end` plus grace.

### Medium

#### M1 — A refund delivered before the completion event is rejected and lost for good

- **Where:** `crates/topup-payments/src/decision.rs:204-229`.
- **What is wrong:** `payment_id` is bound only when a session fact is applied. If
  `charge.refunded` is processed first, `purchase.payment_id` is `None`, so the decision is
  `Reject(Mismatch::Payment)` with a receipt. The receipt makes the host ignore that event id
  from then on. The later `checkout.session.completed` then credits. Stripe does not guarantee
  the delivery order. This order is realistic after endpoint downtime, when both events are
  retried.
- **Proof:** reproduced (`refund_before_completion_is_rejected_and_lost`): refund first gives
  `Reject(Payment)`, then completion gives `Credit`.
- **Impact:** a refunded customer keeps the credits. The host gets no notice.
- **Fix:** for a refund on a purchase that has no bound payment, return a retryable outcome
  (no receipt, non-2xx) or `Effect::RefundPending` that the store keeps and applies when the
  payment binds. Also look up the purchase by `payment_intent` metadata, or fetch the
  PaymentIntent to get `metadata[purchase_id]`.

#### M2 — `charge.refunded` is parsed strictly before attribution, so foreign charges are hard errors

- **Where:** `crates/stripe-protocol/src/topup.rs:155-158`; `crates/stripe-protocol/src/topup_object.rs:75-99`.
- **What is wrong:** Session events check the ownership marker first and treat foreign ones
  as `Ignored`. Refund events have no attribution step. They are fully validated for every
  charge on the account. A charge with no `payment_intent` (legacy Charges API, another app)
  gives `Err(Identity)`. A partly captured charge (`amount_captured != amount`) gives
  `Err(Envelope)`. On a shared account these are another app's normal events. They cause the
  same retry and disabling problem as H2, and then this app also loses its own refund
  notices. This is the ticket-07 point "refunds linked only by payment id". Matching by
  `payment_id` against the host's own rows is sound for attribution: an unknown payment gives
  `RecordOnly(UnknownPurchase)`. The defect is the hard error.
- **Proof:** reproduced (`foreign_charge_refunds_are_hard_errors_before_attribution`):
  `Err(Identity)` and `Err(Envelope)`. A charge with no marker gives a full `Refund` fact.
- **Impact:** endpoint failures caused by other apps, and lost refund notices.
- **Fix:** read `payment_intent` first. A charge with no `payment_intent`, or one whose
  shape this crate does not support, gives `TopupFact::Ignored` (or `Unsupported`), not an
  error. Validate strictly only after the host has matched the payment. Where the charge
  has the marker in its metadata, check it too.

#### M3 — `decide_lifecycle` trusts the caller's "fresh" fact; the event snapshot can be passed and restores access

- **Where:** `crates/subscription-payments/src/lifecycle.rs:151-173`; `crates/subscription-payments/src/fact.rs:53-78` (all fields `pub`).
- **What is wrong:** Correct ordering depends on `latest_incoming` being fetched from Stripe
  under the host's lock. The type does not prove that. `SubscriptionFact` can be built by
  hand, and `event.incoming()` has the same type. The obvious call
  `decide_lifecycle(&e, e.incoming().unwrap(), ...)` compiles and applies stale snapshots.
- **Proof:** reproduced (`snapshot_used_as_latest_lets_stale_event_restore_access`):
  `deleted` (canceled) is applied, then a delayed older `updated` (active) is applied, and the
  stored status is `Active`. `subscription_fact_is_freely_constructible`: a hand-made
  `Active` fact is applied for a `deleted` event.
- **Impact:** a canceled subscription gets access again after out-of-order delivery.
- **Fix:** make `parse_authenticated_subscription` return a distinct `FetchedSubscription`
  type with private fields, and require it in `decide_lifecycle`. Make `SubscriptionFact`
  fields private, with getters.

#### M4 — Disputes and failed refunds are inert; the crate gives no fact for chargebacks

- **Where:** `crates/stripe-protocol/src/topup.rs:159` (`_ => TopupFact::Ignored`); `crates/topup-payments/src/decision.rs:126-130`.
- **What is wrong:** `charge.dispute.created` / `.closed` and `charge.refund.updated`
  (a refund that failed, so `amount_refunded` goes back down) give `Ignored`. That is recorded
  as `ForeignOrUnrelated`. A host that follows the crate never sees a chargeback. To react,
  it must write a second parser outside the verified, typed path.
- **Proof:** reproduced (`disputes_are_ignored`).
- **Impact:** a customer who files a chargeback keeps the credits. A failed refund is not seen.
- **Fix:** add `TopupFact::Dispute { payment_id, amount, status }` and a refund-reversal
  fact, bound to the purchase like `Refund`, as notices (the policy stays host-owned).

### Low

#### L1 — `parse_authenticated_topup_lookup` makes a `VerifiedTopupEvent` from any bytes

- **Where:** `crates/stripe-protocol/src/topup.rs:166-196`.
- **What is wrong:** The type that `decide` accepts as proof can be made from any body. The
  doc says that it "does not authenticate the transport". It is easy to misuse for fulfilment
  from the success redirect, or from a client-sent session JSON.
- **Proof:** reproduced (`lookup_parser_accepts_any_bytes_as_verified`): a hand-written paid
  session gives `Credit`.
- **Impact:** possible free credits in a host that misuses it. Only an integration hazard.
- **Fix:** a separate `LookupEvidence` type, with a name and docs that make the host state
  where the body came from (for example `from_stripe_api_response(raw, &Request)` that takes
  the `session_lookup_request` it answered). Document "never fulfil from the redirect; on
  the success page, only show 'processing' or do a server-side lookup".

#### L2 — The stored Checkout request is not fully bound to the row

- **Where:** `crates/stripe-protocol/src/checkout.rs:225-259`; `crates/topup-payments/src/purchase.rs:172-205` (`validate_record`).
- **What is wrong:** `checkout_request_matches` does not check the ownership marker,
  `line_items[0][quantity]`, the product name, the return URLs or the
  `payment_intent_data` marker. `validate_record` (used by `checkout_action`) does not call
  it at all, so a row whose `amount_minor` differs from the body is still sent.
- **Proof:** reproduced (`checkout_request_matches_ignores_owner_marker`): marker `app_b`
  and quantity 10 still match. `stored_request_amount_not_bound_to_row`: a tampered row still
  gives `SendSameRequest`.
- **Impact:** low. `decide` rejects an amount mismatch, so there is no theft. A corrupted row
  can charge a customer and give nothing (`Reject(Amount)`), or make a session that this app
  ignores.
- **Fix:** compare every field that `checkout_request` writes, and call it from
  `validate_record`.

#### L3 — Subscription return URLs accept any HTTPS origin

- **Where:** `crates/subscription-payments/src/requests.rs:129-142`.
- **What is wrong:** Top-ups use a trusted `ReturnOrigin` plus a path. Subscriptions accept
  any `https://` URL, including `https://evil.example/` and query strings like
  `?next=//evil`. If a host builds the URL from request input, this is an open redirect.
- **Proof:** reproduced (`return_url_and_debug`). `@` and `\` in the authority are refused.
- **Fix:** use the same `ReturnOrigin` + path type as `stripe-protocol`.

#### L4 — `plan_checkout` does not stop the reuse of an idempotency key

- **Where:** `crates/subscription-payments/src/checkout.rs:174-221`.
- **What is wrong:** After an expired attempt, `PersistAndSend` accepts a `new_request` with
  the same `idempotency_key` as the old attempt. Within 24 h Stripe replays the old (expired)
  session, or returns an idempotency error if the parameters changed. Keys are also scoped
  only by Stripe account, so on a shared account two apps with the same key scheme (for
  example `purchase_1`) collide.
- **Proof:** reproduced (`trial_is_per_customer_and_key_reuse_unchecked`). The Stripe effect is
  reasoned.
- **Fix:** refuse a new key equal to `attempt.request_id`. Document: random keys, or keys
  prefixed with the app's ownership value.

#### L5 — Trial eligibility is per Stripe customer only, and the history is not bound to the customer

- **Where:** `crates/subscription-payments/src/checkout.rs:90-102`, `:213-220`; `crates/subscription-payments/src/checkout.rs:25-40`.
- **What is wrong:** `used_trial` looks only at the given customer's history. A user with no
  stored customer (new account, deleted mapping, a former beta user) gets a new `cus_` and a
  new trial. `CompleteHistory::after_last_page` accepts facts of any customer.
- **Proof:** reproduced: a new customer gets `trial_period_days`, and a history item of
  `cus_zzz` is accepted.
- **Fix:** take the expected customer in `after_last_page` and check every item. Document
  that hosts keep a per-user (or per-email, per-card-fingerprint) `trial_used` flag if trial
  abuse matters.

#### L6 — A second active subscription is ignored; when the first is canceled, access is lost

- **Where:** `crates/subscription-payments/src/lifecycle.rs:187-188`.
- **What is wrong:** If a user ends up with two active subscriptions (for example two
  parallel Checkout attempts without a host lock), the second gives
  `CurrentNonterminalWins`. When the first is canceled, it is applied as canceled. The paid
  second subscription is applied only at its next event (up to a month later).
- **Proof:** the first half was reproduced (`second_active_subscription_is_ignored_then_access_lost`). The rest is reasoned.
- **Fix:** return a `DuplicateActive` effect so that the host can alert or refund. On the
  current subscription's terminal event, ask the host for the other non-terminal
  subscriptions.

### Note

- **N1 — API version pin is a hard failure.** `envelope.rs:139-142` refuses every event whose
  `api_version` is not the pinned one (reproduced: `Error::Envelope`). Top-ups pin
  `2024-06-20` and subscriptions pin `2026-08-26.dahlia`. So an app with both needs two
  webhook endpoints, each created with an explicit `api_version`. If the endpoint follows the
  account default, an account upgrade breaks every event. Document this in the setup steps.
- **N2 — `Debug` shows personal data.** `Request` (`stripe-protocol/src/lib.rs:88`) prints
  the body, for example `email=victim%40example.com`. `VerifiedEnvelope` prints the whole
  Stripe object. No secret is in them (reproduced). Use a redacting `Debug` if hosts log these
  values.
- **N3 — One bad secret disables rotation.** `envelope.rs:123-126`: a configured secret
  shorter than 16 bytes makes every verification fail with `Signature`, even when the other
  secret is valid (reproduced). This fails closed, which is correct. But a configuration fault
  looks like an attack. Check secrets at startup with a separate error.
- **N4 — No README or integration guide** for the three crates (quality gate "README with a
  short use-it example"). The fulfilment contract (verified event only, atomic store, receipt
  rules) lives only in rustdoc. There is also no shared "which status grants access" function:
  only the example has `Active | Trialing`.
- **N5 — Errors cannot tell "ignore" from "retry".** `subscription_payments::Error::InvalidEvent`
  covers both a bad signature and a mode mismatch. `topup_payments::Error::InvalidInput`
  wraps every `stripe_protocol` error. Hosts need a documented mapping to an HTTP status: 400
  for a bad signature, 2xx for verified but unsupported, 5xx for a store failure.

## Checked and found correct

- `Stripe-Signature` parsing: duplicate `t` refused; missing `t` refused; whitespace around
  fields accepted; unknown schemes (`v0`) ignored; several `v1` accepted, any one may match;
  more than 16 `v1` refused; a header over 4096 bytes refused; an overflowing `t` refused; a
  trailing comma refused; uppercase hex accepted; leading zeros in `t` fail closed (reproduced).
- The HMAC is over `"{t}."` plus the exact raw bytes, before any JSON parse. A one-byte body
  change fails (reproduced). No payload is parsed or acted on before the MAC check.
- Constant-time compare: `hmac::Mac::verify_slice` (uses `subtle`). All secrets and
  signatures are tried without an early exit.
- Timestamp tolerance is symmetric: +300 s accepted, +301 s and −301 s refused (reproduced).
  `now < 0` and negative `t` refused.
- Secrets: an empty list, an empty secret and secrets under 16 bytes are refused. Rotation with
  2 valid secrets works (reproduced).
- Top-up attribution: the ownership marker is checked before any session fact. Foreign sessions
  are inert. `purchase_id`, `client_reference_id`, customer, `amount_total`, currency, livemode,
  session and PaymentIntent are all compared with the stored row. Paid without a PaymentIntent
  is refused. A paid purchase never moves back. Amounts must be in 1..=`i32::MAX`. Non-integer
  or negative JSON amounts are refused. Prices come from the host (`price_data`), never from the
  client. Metadata and `client_reference_id` are set only by the server request.
- Request encoding: `serde_urlencoded` escapes every value. An email like
  `a@b.c&metadata[user_id]=u_2` cannot inject a parameter (reproduced). Ids are limited to
  `[A-Za-z0-9_-]{1,200}`. Top-up return paths refuse `//`, `\`, `#`, whitespace and control
  characters. Loopback HTTP needs an explicit variant.
- Idempotency for top-ups: the key is stored with the canonical request and resent unchanged.
  Resending stops 30 s before Stripe's 24 h window, then the host must reconcile.
- Subscriptions: unknown event types are inert; unknown statuses are refused; exactly one item
  with quantity 1 is required; `created` breaks ties between replacement subscriptions only,
  never event time.
- No `unsafe` (`unsafe_code = "forbid"` in the workspace). No hand-written crypto
  (`hmac` 0.12 and `sha2` 0.10). `cargo audit`: no advisory (195 crates). `cargo deny check`:
  advisories, bans, licences and sources ok (duplicate-version warnings only). The crates'
  own tests pass (24 tests).
- D7: no product names, secrets or customer data in the three crates.
