---
type: Ticket
title: "05 — Example Worker and measurements"
description: One example Worker that uses all crates together, with CPU time and Wasm size recorded.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["04"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T19:56:00+09:00" }
---

# 05 — Example Worker and measurements

Part of [the map](../map.md).

## Scope

- `examples/worker-starter`: sign-in by magic link and code, a session, one protected page, mail through Mailpit locally. It is the integration test and the copy-ready start for a new product.
- Measure CPU time per request under `wrangler dev` and the Wasm size; record both in each crate README.
- CI: fmt, clippy (native and wasm32), tests, audit, deny, the example build.

## Done when

- [ ] The example runs locally end to end with Mailpit
- [ ] Measurements recorded; CI green
