---
type: Ticket
title: "17 — rate-limit: limits per caller with a pluggable counter"
description: A small crate with the rules for anonymous and token callers, the client address and one refusal, with the counter outside the crate.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T10:14:25+09:00" }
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

- [x] Tests for each step of the order, with a fake counter that records its calls
- [x] Tests for addresses: IPv4, IPv6, mapped, with a zone, empty, very long
- [x] A run under `wrangler dev` shows that the binding adapter of the README refuses after the limit
- [x] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

**Built.** The crate `crates/rate-limit`, with no dependency: `ClientKey`, `TokenKey` and
`Key` (`src/key.rs`), `Level`, `Period`, `OnFailure` and `Levels` (`src/level.rs`), the
port `Counter` (one async method that gives `Count::Within`, `Over` or `Failed`) and the
function `admit` with `Admitted`, `Denied` and `Refusal` (`src/admit.rs`). `admit` takes
the token lookup as a closure and runs it only after the outer level passed, so a host
cannot look the token up before step 1. `check_client` (added after the CTO review)
counts the client at one level for a route with one limit and no token; it and `admit`
share one internal check, so there is one failure rule. The starter now takes its client from
`ClientKey` (its function `client` is gone). README, CHANGELOG, the root README, the CI
list for wasm32 and `crates/PROVENANCE.md` name the crate.

**Measured (2026-12-22, local).**

- 31 tests of the crate (13 for the order and 5 for `check_client`, with a fake counter
  that records its calls; 9 for addresses, 4 for levels). Ten mutations of the order, the failure choice,
  `Retry-After`, the /64 cut, the IPv4 inside IPv6 and the key prefixes each fail a test;
  three mutations of the failure rule also fail a test of `check_client`.
- Under `wrangler dev` (4.176.2, port 8793) a check Worker with the adapter of the README,
  copied as it is: 3 anonymous requests 200, the 4th 429 `Retry-After: 10`; an unknown
  token 401; 2 token requests 200, the 3rd 429 `Retry-After: 60`; a level without a
  binding 429 (`OnFailure::Refuse`); the 11th request 429 at the outer level; another
  client (an IPv6 /64) 200. The code of README steps 2 and 4 and of `check_client` compiles for wasm32;
  `check_client` did not run under `wrangler dev`. The
  check Worker was a throwaway outside the repository.
- Wasm: the check Worker is 24 KB raw, 6.6 KB gzip larger than the same Worker with one
  binding call and no crate (crate and check code together).
- Gates: fmt, clippy native (all features) and wasm32 (CI list with `rate-limit`),
  `cargo test --workspace --all-features` (280 passed), `cargo audit`, `cargo deny check`
  (root and starter) pass. Every file is under 300 lines.

**Open.**

- The D1 lookup of step 4 did not run (no token table in this repository); a run on a
  deployed Worker and its CPU time are not measured.
- The starter end-to-end test (`scripts/e2e.sh`, port 8790) did not run here, because
  ticket 18 changes it in parallel. The client of its send limits is now
  `client:<address>`, so existing send-limit rows of a local D1 count as another client.
- The starter does not use `admit` yet; the ticket did not ask for it.
