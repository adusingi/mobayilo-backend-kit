---
type: Ticket
title: "28 — worker-host: the connections of a Worker"
description: A connection crate for Cloudflare Workers - D1, the rate-limit binding, requests, responses and mail, once for all logic crates.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["25"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:20:00+09:00" }
---

# 28 — worker-host: the connections of a Worker

Part of [the map](../map.md).

## Why

The README of each logic crate shows an adapter for a Worker, and each product copies it. A
correction in a README does not reach the copies.

## Kind of crate

A **connection crate** (decision of the owner, 2027-01-01): it depends on the `worker` crate. No logic
crate may depend on it. It builds for `wasm32-unknown-unknown` only.

## Scope

- **D1**: run one statement and run a batch for the `Statement` and `Value` types of each logic crate
  that has a `sql` module (one trait, one feature for each logic crate, so that a product compiles only
  what it uses). Integers bind as numbers below 2^53, text as strings, blobs as `Uint8Array`, and
  `Null` where the crate has it. Rows come back through `serde`.
- **Rate limit**: the `Counter` of `rate-limit` over the bindings with the names of the levels.
- **Agent surface**: a `worker::Request` to `agent_surface::Request` (the real method, the body limit
  before the read, the configured origin) and the response back, with repeated headers.
- **Caller**: the address from `CF-Connecting-IP`, and the whole function `caller` of the README of
  `agent-surface` (rate limit, token, `Admission`, "last used" after the reply).
- **Mail**: send a prepared request of `mail-delivery` with the time limit of its README.
- **Time**: Unix seconds.
- Logs name a step, never a value.

`examples/worker-starter` uses it and loses its own copies. Its end-to-end and browser tests must pass
with no change of a test.

## Done when

- [ ] `examples/worker-starter` has no adapter of its own for these parts, and its tests pass unchanged
- [ ] The READMEs of the logic crates point to `worker-host` instead of showing a copy, where that is possible; the traits stay for hosts that are not Workers
- [ ] The Wasm size of the starter is measured before and after
- [ ] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
