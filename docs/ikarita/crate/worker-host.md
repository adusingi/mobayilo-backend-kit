---
type: Part
title: "crate worker-host"
description: "The connections of a Cloudflare Worker for the logic crates of this repository: D1, the rate-limit bindings, the requests and the callers of agent-surface, and mail."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `worker-host`

# crate `worker-host`

- Kind: crate
- Output: library
- Code: [`crates/worker-host/src/lib.rs`](../../../crates/worker-host/src/lib.rs)
- Tags: `worker`

## What it does

The `description` in `Cargo.toml`: The connections of a Cloudflare Worker for the logic crates of this repository: D1, the rate-limit bindings, the requests and the callers of agent-surface, and mail.

The doc comment:

> The connections of a Cloudflare Worker for the logic crates of this
> repository. A logic crate gives a statement, a limit, a request or a
> decision; this crate runs it with the `worker` crate. So each product
> has no copy of these parts.
>
> Each logic crate has a cargo feature of the same name, all off by
> default. `stripe-protocol` is the one for both payment crates, and `d1`
> is for the statements of the product itself.
>
> Modules: `d1` runs statements, `limits` counts with the rate-limit
> bindings, `surface` turns requests and responses into the ones of
> `agent-surface`, `caller` decides who sends a request, and `mail` sends
> one prepared email. `body` reads a body up to a limit, `error` holds the
> one error type.
>
> Log lines and errors name a step, never a value.

## Entry points and pages

None.

## Uses

- [crate `agent-activity`](agent-activity.md) · exact · Cargo dependency · [`crates/worker-host/Cargo.toml:17`](../../../crates/worker-host/Cargo.toml#L17)
- [crate `agent-surface`](agent-surface.md) · exact · Cargo dependency, and 2 relations of parts inside · [`crates/worker-host/Cargo.toml:18`](../../../crates/worker-host/Cargo.toml#L18)
- [crate `api-tokens`](api-tokens.md) · exact · Cargo dependency, and 2 relations of parts inside · [`crates/worker-host/Cargo.toml:19`](../../../crates/worker-host/Cargo.toml#L19)
- [crate `forms`](forms.md) · exact · Cargo dependency · [`crates/worker-host/Cargo.toml:20`](../../../crates/worker-host/Cargo.toml#L20)
- [crate `mail-delivery`](mail-delivery.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/worker-host/Cargo.toml:23`](../../../crates/worker-host/Cargo.toml#L23)
- [crate `newsletter`](newsletter.md) · exact · Cargo dependency · [`crates/worker-host/Cargo.toml:24`](../../../crates/worker-host/Cargo.toml#L24)
- [crate `passwordless-auth`](passwordless-auth.md) · exact · Cargo dependency · [`crates/worker-host/Cargo.toml:25`](../../../crates/worker-host/Cargo.toml#L25)
- [crate `rate-limit`](rate-limit.md) · exact · Cargo dependency, and 3 relations of parts inside · [`crates/worker-host/Cargo.toml:26`](../../../crates/worker-host/Cargo.toml#L26)
- [crate `stripe-protocol`](stripe-protocol.md) · exact · Cargo dependency · [`crates/worker-host/Cargo.toml:28`](../../../crates/worker-host/Cargo.toml#L28)

Indirect: 2 more parts, through the parts above.

## Used by

None.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 7 parts inside, 4 related parts outside and 9 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `worker-host::caller`](worker-host/caller.md) · Who sends a request: the rate limits, then the token, as the decision that `agent-surface` needs, and then what the token may do. · uses 4, used by 0
- [module `worker-host::error`](worker-host/error.md) · The one error type of the crate. · uses 0, used by 0
- [module `worker-host::limits`](worker-host/limits.md) · Counts the levels of `rate-limit` with the rate-limit bindings. · uses 1, used by 0
- [module `worker-host::mail`](worker-host/mail.md) · Sends one email that `mail-delivery` prepared, with the `fetch` of the Worker. · uses 2, used by 0
- [module `worker-host::surface`](worker-host/surface.md) · The requests and responses of `agent-surface` in a Worker. · uses 2, used by 0

### Row 2

- [module `worker-host::body`](worker-host/body.md) · Reads a body without trust in its `Content-Length`. · uses 0, used by 2
- [module `worker-host::d1`](worker-host/d1.md) · Runs the statements of the logic crates on D1. · uses 0, used by 1
