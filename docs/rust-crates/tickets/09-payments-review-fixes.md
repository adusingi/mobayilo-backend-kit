---
type: Ticket
title: "09 — Fix the security review findings in the Stripe crates"
description: Close findings H1, H2, M1–M4, L1–L6 and the notes of the payments security review, and add a reference D1/SQLite adapter.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["04"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T20:46:23+09:00" }
---

# 09 — Fix the security review findings in the Stripe crates

Part of [the map](../map.md). Source: [the review](../reviews/04-payments.md). Each finding has a reproduction or reasoning there; first turn each one into a failing test, then fix. No application uses these crates from this repository yet, so the API may change.

## Scope

- **H1 — exactly-once credit depends on host code.** Make the safe path the only path, as in `passwordless-auth`: the crate provides the schema and the exact SQL (statement builders, no storage trait) for "record receipt + mark purchase paid + credit" as ONE atomic unit that works on D1 (a single batch; no interactive transaction) and on SQLite/Postgres. The guard is on the purchase row (`UPDATE … WHERE id = ? AND fulfilled_at IS NULL … RETURNING`), not only on the receipt id, so a retry, a second event type for the same payment and an API lookup all credit at most once. Add an example crate on real SQLite that proves it with concurrent deliveries, like `examples/passwordless-sqlite`.
- **H2 — the subscription verifier needs trusted facts before it verifies.** Split it: (1) verify the signature and parse to a typed, verified event that carries the customer, subscription, price and ownership marker; (2) the host loads its own row by those verified ids; (3) a pure decision compares the event with the row. Events of another application on a shared account, unknown event types and unknown prices return a typed "ignore, answer 2xx" outcome, never a hard error. Errors say whether Stripe should retry (N5).
- **M1 — refund before completion.** A refund or dispute for a purchase that is not yet fulfilled must mark it so that a later completion does not credit.
- **M2 — strict parsing of `charge.refunded` before matching.** Match first; an event that is not ours is ignored (2xx), not an error.
- **M3 — `decide_lifecycle` trusts a caller-built "fresh" fact.** The fresh-state type can be built only from a parsed Stripe API response (private constructor); document that the host must fetch the subscription after an event.
- **M4 — disputes and failed refunds.** Add typed facts for `charge.dispute.created`/`closed` and `refund.failed` so a host can reverse or restore credit.
- **L1** the lookup parser's output type cannot be used where a verified event is required. **L2** the stored-request check covers the ownership marker, quantity and return URLs, and `checkout_action` runs it. **L3** return URLs must be on the configured origin. **L4** idempotency keys include the application and the attempt. **L5** trial eligibility is checked per application user, and the history is filtered to the customer. **L6** a second active subscription keeps access when the first is canceled.
- **N1–N4.** A README and CHANGELOG for each of the three crates: the pinned Stripe API version and how to set it on the endpoint; one shared function for "which status grants access"; `Debug` does not print customer emails; one bad secret in the rotation list does not stop verification with the others.

## Done when

- [ ] Each High and Medium finding has a test that failed before the fix and passes after it
- [ ] The SQLite example proves exactly-once credit under concurrent and repeated deliveries, D1 style
- [ ] All gates of the map pass on this branch (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] `## Outcome` written, with every API change listed
