---
type: Ticket
title: "31 — Independent review and release 0.7.0"
description: A fresh agent attacks the new crates and the changes, the findings are fixed, and the owner approves the tag.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["26", "27", "28", "29", "30"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:20:00+09:00" }
---

# 31 — Independent review and release 0.7.0

Part of [the map](../map.md).

## Scope

- A fresh agent that wrote none of the code reviews tickets 26 to 30. It gets the tickets and the code, and
  **not** the opinion of the CTO session. It also answers: is each changed file part of its ticket?
- Each finding gets a correction with a test that fails without it.
- `llms.txt` on the website of the kit (404 today), made from the READMEs by `site/build.py`.
- Version 0.7.0, CHANGELOGs, "Upgrade from 0.6.0", the website.
- **Measure:** the number of review rounds for each ticket, to compare with the four rounds of sign-in and
  payments.

## Done when

- [ ] Review written in `reviews/`, every finding closed or accepted with a reason
- [ ] The owner said yes to the push, the tag and the deployment
