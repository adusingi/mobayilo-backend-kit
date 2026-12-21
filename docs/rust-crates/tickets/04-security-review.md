---
type: Ticket
title: "04 — Independent security review"
description: A fresh reviewer checks every crate against the security gate before the owner accepts it.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["02", "03"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T19:56:00+09:00" }
---

# 04 — Independent security review

Part of [the map](../map.md).

## Scope

- A reviewer that wrote none of the code reads every crate and runs the tests.
- Check the security gate of the map line by line; try to break single use, attempt limits, secret handling, signature checks (Stripe webhooks), and error text.
- Output: findings with severity, a reproduction for each, and a verdict per crate.

## Done when

- [ ] Every finding is fixed or has a recorded decision
- [ ] The CTO acceptance report for the owner is written
