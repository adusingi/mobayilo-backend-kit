---
type: Changelog
title: rate-limit changelog
description: Changes of the rate-limit crate, newest first.
tags: [rust, rate-limit, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

### Documentation

- In a Cloudflare Worker, the new crate `worker-host` does the connections, so the README points to
  it and not to an adapter to copy. No code change.

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

### Added

- `check_network(counter, level, &NetworkKey)`: counts the network of a client at one
  level, with the one failure rule of the crate (the same as `check_client`), for a
  limit of a whole network next to the limit of the client.
- `Key::Network(&NetworkKey)`: the key that a counter receives for it. Its text is the
  text of the `NetworkKey` (`network:…`).

### Upgrade

- `Key` has a new variant. A `match` on `Key` without a `_` arm stops to compile: add
  `Key::Network(network) => …`. A counter that uses `key.as_str()` needs no change.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

## 0.3.1 — 2026-12-22

No change; the version follows the workspace.

## 0.3.0 — 2026-12-22

### Added

- `NetworkKey::from_address`: the network of a client, for a limit of a whole network
  (for example the network limit of the send limits of `passwordless-auth`). IPv6 is
  cut to its /48 (`network:2001:db8:1::/48`); IPv4, also inside IPv6, stays whole
  (`network:203.0.113.7`); a missing or invalid address is the one shared key
  `network:unknown`. The prefix `network:` keeps it different from every `ClientKey`.

### Upgrade from 0.2.0

Nothing to change: the API of 0.2.0 is the same.

## 0.2.0 — 2026-12-22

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
- A dev-dependency on `api-tokens`: `tests/readme_api_tokens` compiles and runs the
  README steps 2 and 4 against it with a fake store, and keeps the README blocks equal
  to that code.
- `check_client`: the client at one level, for a route with one limit and no token
  (a web page, the sign-in form). It gives `Result<(), Refusal>` and applies the
  `OnFailure` of the level with the same internal check as `admit`.

### Changed (review 19a, before the first release)

- `admit` takes the result of the host's token parser, `Result<Option<P>, F>` (for
  example `TokenFormat::from_headers` of `api-tokens`), instead of the token text, and
  gives the parsed `P` to the lookup. No token text goes through the crate. `Err(_)`
  counts the client at the outer level and then gives `Denied::UnknownToken`, without a
  lookup, so a flood of malformed tokens is limited at the outer level.
- README step 4 uses `api-tokens`: `from_headers` before `admit`, `sql::find_active`
  and `FindActive::accepted` in the lookup (so a revoked token and a token of another
  app are refused), and `TokenKey` from the row id.
