---
type: Ticket
title: "28 — worker-host: the connections of a Worker"
description: A connection crate for Cloudflare Workers - D1, the rate-limit binding, requests, responses and mail, once for all logic crates.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["25"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:55:00+09:00" }
---

# 28 — worker-host: the connections of a Worker

Part of [the map](../map.md).

## Why

The README of each logic crate shows an adapter for a Worker, and each product copies it. A
correction in a README does not reach the copies.

## Kind of crate

A **connection crate** (decision of the owner, 2027-01-01): it depends on the `worker` crate. No logic
crate may depend on it. It runs on `wasm32-unknown-unknown` only.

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

- [x] `examples/worker-starter` has no adapter of its own for these parts, and its tests pass unchanged
- [x] The READMEs of the logic crates point to `worker-host` instead of showing a copy, where that is possible; the traits stay for hosts that are not Workers
- [x] The Wasm size of the starter is measured before and after
- [x] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

Written by the worker on 2027-01-01, on the branch `feat/28-worker-host`. No other agent has reviewed
the change yet; that is ticket 31.

### What is there

- `crates/worker-host`, with one feature for each part, all off by default: `d1`, `agent-surface`,
  `api-tokens`, `forms`, `mail-delivery`, `newsletter`, `passwordless-auth`, `rate-limit` and
  `stripe-protocol`.
- `d1::{rows, one, run, batch}` for the statements of each logic crate, and for the own statements of a
  product through the trait `Statement`.
- `Bindings` (the `Counter` of `rate-limit`), `surface::{request, response}`, `caller` and `mail::send`.
- `examples/worker-starter` uses it and has no adapter of its own for these parts.
- `examples/agent-worker`, a new test Worker with an agent surface, tokens and permissions. Its script
  runs on the local Workers runtime, with real bindings, and the CI runs it.

### What was measured

- The Wasm of the starter: 838 335 bytes before, 835 325 after; 297 728 and 295 094 bytes with
  `gzip -9`. So it is 0.4 % and 0.9 % smaller.
- 293 end-to-end and 241 browser checks of the starter pass, with no change of a test.
- 77 checks of `examples/agent-worker` pass. Over REST, MCP and A2A: no token, a malformed, an unknown
  and a good token, a token without the permission, a reached limit, a missing binding, and a body that
  is too large, with and without `Content-Length`.
- 31 guards were turned off one at a time. A test failed for 30 of them. The other one is the answer
  without a body for a status like 204: the local runtime also accepts an empty body there, so no test
  can see the difference. It stays, because the Fetch standard asks for it.
- All gates passed on a local computer. Nothing was run on a deployed Worker or on a real D1.

### Decisions that the design did not have, or that differ

- **The crate also compiles for the native target**, because the `worker` crate does. So it is a normal
  member of the workspace, and the normal gates cover it. The CI has one more step for wasm32, with all
  features and with each one alone.
- **One feature for both payment crates**, `stripe-protocol`: they share one type of statement.
- **`Content-Length` is not read at all.** The reader stops one byte after the limit, and then the registry
  answers 413 in the form of each interface.
- **A request without `CF-Connecting-IP` gets the key `client:unknown`.** All such requests share one
  limit.
- **"Last used" starts beside the reply** in `wait_until`, and the reply does not wait for it. It is also
  written for a call that the permission check refuses later.
- **`mail::send` gives the `DeliveryOutcome` of `mail-delivery`** and no error type of its own.
- **Errors have no text of D1**, because that text can hold a value. So the log says which step failed,
  not why.
- **D1 with no number of changed rows is an error, not 0**, because a guard reads that number.

### What stays open

- Two guards have no test, because the local runtime gives no way to cause them: a rate-limit binding
  that exists and throws, and a D1 result without a number of changed rows.
- CPU time and the real limits of Cloudflare need a deployed Worker.
- The page of the crate on the site, and the tag in its README, come with the release of 0.7.0.
