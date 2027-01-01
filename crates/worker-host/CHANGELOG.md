---
type: Changelog
title: worker-host changelog
description: Changes of the worker-host crate, newest first.
tags: [rust, cloudflare-workers, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

Corrected before the release (review 31):

- `surface::request` takes the `Admission` of the caller. A caller over its limit, or with a
  refused token, costs no body and gets its answer at once.
- `Caller::answer`: the permission of a token before each tool, in one place. A tool that has no
  permission in the list of the product is closed for every token. `Admission::Allowed` with no
  token runs public tools only.
- `Origin::new` refuses the default port and the port 0 with `Error::OriginPort`, which says what
  is wrong.
- `Bindings::failed` is only for a count that refused. A level with `OnFailure::Allow` that cannot
  count no longer turns a later 429 into a 503.

Added (ticket 30):

- The feature `agent-activity`: its statements run with `d1`.
- A reference to a statement is a statement too, so one batch can hold statements of more than
  one crate: `&[&change as &dyn Statement, &record]`.

Added (ticket 28): the crate.

- `d1`: `rows`, `one`, `run`, `batch` and `prepare` for the statements of `passwordless-auth`,
  `api-tokens`, `forms`, `newsletter` and both payment crates, and for your own.
- `limits::Bindings`: the counter of `rate-limit` over the rate-limit bindings.
- `surface`: `Origin`, `request` and `response` for `agent-surface`.
- `caller::caller`: the limits, the token and "last used" of one request.
- `mail::send`: one email of `mail-delivery`, with a time limit of 10 seconds.
- `now`, `method`, `client_address`, and `Error`, which names a step and holds no value.
