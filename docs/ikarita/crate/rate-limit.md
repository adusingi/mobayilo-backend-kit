---
type: Part
title: "crate rate-limit"
description: "Rate limits per caller with a pluggable counter: the client key from an address, levels for outer, anonymous and token callers, one order of checks, and a refusal with Retry-After."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `rate-limit`

# crate `rate-limit`

- Kind: crate
- Output: library
- Code: [`crates/rate-limit/src/lib.rs`](../../../crates/rate-limit/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Rate limits per caller with a pluggable counter: the client key from an address, levels for outer, anonymous and token callers, one order of checks, and a refusal with Retry-After.

The doc comment:

> Rate limits per caller, with the counter outside the crate.
>
> The host gives the client address that it trusts, its [`Levels`], a
> [`Counter`] (for example an adapter of the Cloudflare rate-limit
> binding) and the result of its own token parser (for example
> `TokenFormat::from_headers` of `api-tokens`); the crate never sees the
> text of a token. [`admit`] runs the checks of one request in a fixed
> order:
>
> 1. The client at the outer level. A refusal stops here, before any
>    token lookup.
> 2. No token: the client at the anonymous level.
> 3. A malformed token: [`Denied::UnknownToken`], counted at the outer
>    level only.
> 4. A token: the host looks it up. Found: the token at the token level.
>    Not found: [`Denied::UnknownToken`], never the anonymous level.
>
> A route with one limit and no token uses [`check_client`], and a limit
> of a whole network uses [`check_network`], both with the same failure
> rule.
>
> The crate is pure: no I/O and no dependency. A counter gives only
> "within", "over" or "failed", so a [`Refusal`] carries the seconds for
> `Retry-After` and no "remaining" number.
>
> [`NetworkKey`] is the network of a client (an IPv6 /48), for a limit
> of a whole network.
>
> Modules: `key` makes the keys that a counter receives and the network key, `level` holds a
> limit and what a counter failure means, `admit` is the order and the check of one level.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 3 relations of parts inside · [`crates/worker-host/Cargo.toml:25`](../../../crates/worker-host/Cargo.toml#L25)

## Neighbours

```mermaid
flowchart TB
  crate__rate_limit("crate rate-limit · library"):::this
  crate__worker_host("crate worker-host · library")
  crate__worker_host --> crate__rate_limit
  classDef this stroke-width:3px
```

## Inside

This part has 3 parts inside, 1 related part outside and 3 relations.

```mermaid
flowchart TB
  crate__worker_host("crate worker-host · library"):::outside
  subgraph crate__rate_limit ["crate rate-limit · library"]
    crate__rate_limit__admit["module admit"]
    crate__rate_limit__key["module key"]
    crate__rate_limit__level["module level"]
  end
  crate__worker_host -.-> crate__rate_limit__admit
  crate__rate_limit__admit -.-> crate__rate_limit__key
  crate__rate_limit__admit -.-> crate__rate_limit__level
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `rate-limit::admit`](rate-limit/admit.md) · The order of the checks of one request, the counter port and the outcomes. · uses 2, used by 1

### Row 2

- [module `rate-limit::key`](rate-limit/key.md) · The keys that a counter receives: the client of a request, from the address that the host trusts, and a token that the host found; and the network of the client, for a limit of a whole network. · uses 0, used by 1
- [module `rate-limit::level`](rate-limit/level.md) · A level: one limit for one kind of caller, and what a counter failure means at that level. · uses 0, used by 1
