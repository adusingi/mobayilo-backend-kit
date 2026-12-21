---
type: Ticket
title: "13 — Stripe crates hardening after the third review"
description: Close findings P-M1, P-M2, P-L1–P-L3 and the notes of the third-round payments review, then freeze the contract for the first release.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["11"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T01:45:03+09:00" }
---

# 13 — Stripe crates hardening after the third review

Part of [the map](../map.md). Source: [the third-round review](../reviews/11-payments-recheck-2.md). Test first. This is the last fix round before the owner's acceptance: after it, the remaining risks are stated in the READMEs, not fixed.

## Decisions (CTO, for the owner, 2026-12-22 — the owner can change them)

- **The `past_due` grace window starts when the database first stores the `past_due` state**, at the database clock, and stays fixed while the state stays `past_due`. It is cleared only when Stripe reports a paying state. Reason: Stripe gives no "failed since" field; the period start cuts off a customer who fails in the middle of a period. This start can be later than the real failure by the delivery delay, never earlier, so a customer is never cut early, and access is bounded by the policy plus that delay.
- **Money records are never pruned while they can still change a credit.** A refund or dispute that is not bound to a purchase is kept. Reason: a lost refund is a money loss; the storage cost is small.

## Scope

- **P-M1 (Medium) — a pruned unbound refund gives full credit later.** Implement the decision; the lookup path must find a refund or dispute stored before the purchase was bound, whatever its age. Add the reviewer's scenario as a test (completion event never processed, refund stored, 30+ days pass, prune, lookup).
- **P-M2 (Medium) — the grace window starts at the period start.** Implement the decision. Tests: failure on day 25 of a period keeps access for the whole window; a state that was never stored does not move the window; paying and failing again starts a new window only after a stored paying state; plan change, pause and resume do not restart the window while the state stays `past_due`.
- **P-L1 — the revision is a free integer.** Make the safe path the only path: an opaque type that only `select_customer` output can produce, consumed by the upsert; a host cannot pass 0 or a value read after the fetch without writing visibly wrong code. Add a test for the review's two misuse cases.
- **P-L2 — an ignored refresh leaves the row unsettled forever.** An ignored refresh settles the row or reports `unsettled: true` truthfully, with a bounded number of Stripe calls.
- **P-L3 — `release_charge_hold` during an open dispute.** Disputes are stored; the release statement refuses while one is open.
- **Notes.** `Statement` `Debug` does not print bound values. A terminal status with an empty items list is applied. The ordering tests gain price change, cancel + reactivation, terminal states, and refreshes interleaved with deliveries. CHANGELOG states that tables from the earlier contract must be recreated (no release exists yet).
- Update READMEs (add "Risks you accept" in plain words, from the review's list), CHANGELOGs and `examples/payments-sqlite`. Mark the contract frozen for the first release.

## Done when

- [ ] P-M1, P-M2, P-L1, P-L2, P-L3 each have a test that failed before the fix and passes after it
- [ ] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] Each README has a "Risks you accept" section
- [ ] `## Outcome` written with every contract change
