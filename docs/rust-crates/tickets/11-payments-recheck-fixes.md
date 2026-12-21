---
type: Ticket
title: "11 — Fix the second-round review findings in the Stripe crates"
description: Close findings R-M1, R-M2, R-M3, R-L1–R-L3 and the notes of the second-round payments review.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["09"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T01:00:50+09:00" }
---

# 11 — Fix the second-round review findings in the Stripe crates

Part of [the map](../map.md). Source: [the second-round review](../reviews/09-payments-recheck.md). Test first: each finding gets a test that fails before its fix.

## Decisions (CTO, for the owner, 2026-12-22 — the owner can change them)

- **`past_due` access.** A subscription in `past_due` keeps access only inside a grace window that starts at the first failed payment; the window is a host setting (`PastDuePolicy`: `Deny`, or `Grace { days }`), default 7 days. Never unlimited. Reason: unlimited access without payment is a money loss; an immediate cut punishes a customer whose card failed once.
- **Supported databases.** The SQL contract is for D1 and SQLite. PostgreSQL is not supported in this release; the READMEs say so plainly (R-N1) instead of implying it.

## Scope

- **R-M1 (Medium) — the same application's subscription Checkout gives a 5xx on the top-up endpoint.** Each crate recognises the other mode as "not mine" and returns the typed ignore outcome (2xx). Add a test with both crates receiving every event of a top-up and of a subscription signup: neither ever returns an error for the other's events. Consider one shared classification in `stripe-protocol`.
- **R-M2 (Medium) — non-final subscription states are ordered by host time.** Order by facts from Stripe, not by the host clock: record the time before nothing; use the event's `created` and the fetched object's own fields to decide which state is newer, and when order cannot be decided return `RefreshFirst` instead of `Denied`. A stale `incomplete` can never replace `active`; a newer `unpaid` can never lose to an older `active`. Extend the interleaving tests so fetched states are not fixed in advance (slow fetches, out-of-order answers).
- **R-M3 (Medium) — `past_due` grants access with no limit.** Implement the decision above.
- **R-L1** document precisely what the "own Stripe answer" types can and cannot prove, and make the host-facing function names say it (the bytes must come from the host's own HTTPS call to Stripe). **R-L2** add the statement that clears an "unsupported" hold after an operator decision, and the query that lists held purchases. **R-L3** a cancellation or deletion event is honoured even when the subscription has an unsupported shape.
- **Notes.** R-N2: the SQL contract documents and the example checks that amounts stay inside the 53-bit range. R-N3: `CustomerRequest` `Debug` does not print the email. R-N4: prune statements for receipts, foreign charge rows and old subscription rows. R-N6: the idempotency-key edge cases named in the review.
- Update READMEs, CHANGELOGs and `examples/payments-sqlite`.

## Done when

- [ ] R-M1, R-M2, R-M3 each have a test that failed before the fix and passes after it
- [ ] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] `## Outcome` written with every API change
