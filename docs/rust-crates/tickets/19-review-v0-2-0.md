---
type: Ticket
title: "19 — Independent review and release 0.2.0"
description: A fresh agent attacks the new crates, the fixes get a second review, and the owner approves the tag.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["15", "16", "17", "18"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T09:51:50+09:00" }
---

# 19 — Independent review and release 0.2.0

Part of [the map](../map.md).

## Scope

- A reviewer that wrote none of the code reviews tickets 15 to 18: token storage and format, races between statements on D1, the order of the limits, the MCP origin and header rules, output that an agent or a browser could misread, secrets in `Debug` and errors, mutations of the SQL guards.
- Fix each finding test-first. A second review covers the fixes, because in the first release each fix round made new problems.
- Version 0.2.0, CHANGELOGs, README. The owner approves the push and the tag.

## Done when

- [ ] The reviews are in `reviews/`, each with a verdict
- [ ] No open finding above Low; the open Low findings are in "Risks you accept"
- [ ] CI is green on GitHub for the release commit
- [ ] The owner accepted each new crate
