---
type: Ticket
title: "17 — rate-limit: limits per caller with a pluggable counter"
description: A small crate with the rules for anonymous and token callers, the client address and one refusal, with the counter outside the crate.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T09:51:50+09:00" }
---

# 17 — rate-limit: limits per caller with a pluggable counter

Part of [the map](../map.md).

## Decision

The counters are in the rate-limit binding of Cloudflare. Reason: no database write and no extra network call for each request. A D1 write for each request uses the 100,000 daily row writes of the free plan, and a Durable Object has 100,000 daily requests on that plan. Effect: the count is approximate and separate for each Cloudflare location. Exact limits, for example for emails, stay in SQL (`passwordless-auth`).

## Scope

- `ClientKey`: from the address text that the host trusts. IPv4 as it is, IPv6 cut to /64, IPv4 inside IPv6 as IPv4. A missing or invalid address gives one shared key, which is stricter. The starter example has this function; move it here and use it there.
- `Level`: a name, a limit and a period (10 or 60 seconds, which is what the binding accepts). The host defines its levels, for example `outer`, `anonymous`, `token`.
- `Counter`: one async method, "count this key at this level", that gives yes, no or failure. The README has the adapter for the binding (a few lines) and the `wrangler.jsonc` part.
- The order for a request, as one function that a host cannot use wrongly:
  1. Count the client at the outer level. Refused: stop, with no database lookup.
  2. No token: count the client at the anonymous level.
  3. Token found by the host: count the token at the token level. Token not found: a refusal of its own kind (401), never the anonymous level.
- A counter failure: allow or refuse, set for each level by the host, with no default that hides the choice.
- `Refusal` with the seconds for `Retry-After`. The binding gives only yes or no, so the crate promises no "remaining" number.
- Different kinds of key never share a counter: a client key and a token key cannot be equal.

## Done when

- [ ] Tests for each step of the order, with a fake counter that records its calls
- [ ] Tests for addresses: IPv4, IPv6, mapped, with a zone, empty, very long
- [ ] A run under `wrangler dev` shows that the binding adapter of the README refuses after the limit
- [ ] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
