---
type: Changelog
title: worker-host changelog
description: Changes of the worker-host crate, newest first.
tags: [rust, cloudflare-workers, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:50:00+09:00" }
---

# Changelog

## Unreleased

Added (ticket 28): the crate.

- `d1`: `rows`, `one`, `run`, `batch` and `prepare` for the statements of `passwordless-auth`,
  `api-tokens`, `forms`, `newsletter` and both payment crates, and for your own.
- `limits::Bindings`: the counter of `rate-limit` over the rate-limit bindings.
- `surface`: `Origin`, `request` and `response` for `agent-surface`.
- `caller::caller`: the limits, the token and "last used" of one request.
- `mail::send`: one email of `mail-delivery`, with a time limit of 10 seconds.
- `now`, `method`, `client_address`, and `Error`, which names a step and holds no value.
