---
type: Ticket
title: "19 — Independent review and release 0.2.0"
description: A fresh agent attacks the new crates, the fixes get a second review, and the owner approves the tag.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["15", "16", "17", "18"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T13:47:11+09:00" }
---

# 19 — Independent review and release 0.2.0

Part of [the map](../map.md).

## Scope

- A reviewer that wrote none of the code reviews tickets 15 to 18: token storage and format, races between statements on D1, the order of the limits, the MCP origin and header rules, output that an agent or a browser could misread, secrets in `Debug` and errors, mutations of the SQL guards.
- Fix each finding test-first. A second review covers the fixes, because in the first release each fix round made new problems.
- Version 0.2.0, CHANGELOGs, README. The owner approves the push and the tag.

## Done when

- [x] The reviews are in `reviews/`, each with a verdict
- [x] No open finding above Low; the open Low findings are in "Risks you accept"
- [x] CI is green on GitHub for the release commit
- [x] The owner accepted each new crate

## Outcome

- Reviews 19a and 19b, their fixes, recheck 19c by another agent (verdict: release all crates) and the fixes of its three Low findings are in `reviews/`.
- Version 0.2.0 is prepared: versions, CHANGELOGs, README with "Upgrade from 0.1.0".
- CTO review of the release commit: all gates (435 tests), both conformance scripts and the starter end-to-end test (43 of 43) pass locally.
- The owner accepted the new crates and approved the release on 2026-12-22. `development` and `main` are at `961ba2c`, CI is green on that commit (all four jobs), and the tag `v0.2.0` points at it. A new project with all nine crates from the tag builds.
- Not verified: a deployed Worker, D1 in the cloud, a real email.
