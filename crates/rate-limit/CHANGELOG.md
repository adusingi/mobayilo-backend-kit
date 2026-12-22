---
type: Changelog
title: rate-limit changelog
description: Changes of the rate-limit crate, newest first.
tags: [rust, rate-limit, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:06:08+09:00" }
---

# Changelog

## Unreleased

First version (ticket 17).

### Added

- `ClientKey::from_address`: IPv4 as it is, IPv6 cut to /64, IPv4 inside IPv6 as
  IPv4, and the one shared key `client:unknown` for a missing or invalid address
  (also one with a zone, or longer than `MAX_ADDRESS_BYTES`). It replaces the
  function `client` of `examples/worker-starter`; the client of the send limits of
  the starter is now `client:<address>`.
- `TokenKey` and `Key`: a client key starts with `client:` and a token key with
  `token:`, so the two are never equal.
- `Level`, `Period` (10 or 60 seconds), `OnFailure` (no default) and `Levels`
  (outer, anonymous, token).
- `Counter` with one async method that gives `Count::Within`, `Over` or
  `Failed`; the README has the adapter for the Cloudflare rate-limit binding.
- `admit`: the order of the checks of one request. The token lookup runs only after
  the outer level passed; an unknown token is `Denied::UnknownToken`, never the
  anonymous level. `Refusal` gives the level and the seconds for `Retry-After`.
- `check_client`: the client at one level, for a route with one limit and no token
  (a web page, the sign-in form). It gives `Result<(), Refusal>` and applies the
  `OnFailure` of the level with the same internal check as `admit`.
