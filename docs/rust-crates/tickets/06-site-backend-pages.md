---
type: Ticket
title: "06 — Backend page on the design-system site"
description: One public page on the design-system website that presents the backend crates and links to this repository.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T07:53:38+09:00" }
---

# 06 — Backend page on the design-system site

> **Scope changed on 2026-12-22 (owner):** the crates moved to the dedicated repository `adusingi/mobayilo-backend-kit`. This ticket is now one "Backend" page on the design-system site that links to this repository. The root README, LICENSE, CONTRIBUTING and SECURITY files exist here already.

Part of [the map](../map.md).

## Scope

- The website (`site/`) gets a Backend section: one page per crate (what it does, install by git tag, a short example, security notes), and an overview of how the crates fit together.
- Content comes from the crate READMEs, so the two cannot drift.
- Root README, LICENSE check for the crates, CONTRIBUTING and SECURITY notes for an open-source audience.

## Done when

- [ ] Pages build and match the site's design, checked in a browser
- [ ] First version tag proposed to the owner
