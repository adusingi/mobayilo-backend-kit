---
type: Ticket
title: "04 — Independent security review"
description: A fresh reviewer checks every crate against the security gate before the owner accepts it.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["02", "03"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T19:15:16+09:00" }
---

# 04 — Independent security review

Part of [the map](../map.md).

## Scope

- A reviewer that wrote none of the code reads every crate and runs the tests.
- Check the security gate of the map line by line; try to break single use, attempt limits, secret handling, signature checks (Stripe webhooks), and error text.
- Output: findings with severity, a reproduction for each, and a verdict per crate.

## Done when

- [x] Every finding is fixed or has a recorded decision
- [ ] The CTO acceptance report for the owner is written

## Outcome

Closed by the owner on 2026-12-23. The work was done before the release `v0.1.0`.

- **Reviews.** A first review and three later rounds, by reviewers that wrote none of the code. Sign-in and mail:
  [04](../reviews/04-auth-mail.md), [08](../reviews/08-auth-recheck.md),
  [10](../reviews/10-auth-recheck-2.md), [12](../reviews/12-auth-final.md). Payments:
  [04](../reviews/04-payments.md), [09](../reviews/09-payments-recheck.md),
  [11](../reviews/11-payments-recheck-2.md), [13](../reviews/13-payments-final.md).
- **Corrections.** Tickets 08 to 14, all resolved. What stays is in "Risks you accept" of
  each crate README. The CTO session checked the last corrections
  ([ticket 14](14-final-polish.md)) itself; no reviewer read them again in that round.
- **Acceptance report.** No separate report was written, so that box stays open. Its place
  is taken by the verdicts of the reviews, the [decisions](../decisions.md) that the owner
  confirmed on 2026-12-22, and the release `v0.1.0`.
