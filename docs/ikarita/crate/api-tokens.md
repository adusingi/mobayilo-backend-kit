---
type: Part
title: "crate api-tokens"
description: "API keys with a readable prefix: made from 192 random bits, stored only as a SHA-256 digest, read from the request headers, with the D1 and SQLite storage contract."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `api-tokens`

# crate `api-tokens`

- Kind: crate
- Output: library
- Code: [`crates/api-tokens/src/lib.rs`](../../../crates/api-tokens/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: API keys with a readable prefix: made from 192 random bits, stored only as a SHA-256 digest, read from the request headers, with the D1 and SQLite storage contract.

The doc comment:

> API keys with a readable prefix, stored only as a SHA-256 digest.
>
> A token is a host prefix (for example `app_live_`) and 32 base64url
> characters from 24 random bytes (192 bits). [`TokenFormat::generate`]
> makes one; the new token is a [`NewToken`], which shows its text only
> through [`NewToken::reveal`]. [`TokenFormat::parse`] and
> [`TokenFormat::from_headers`] refuse every other shape before a hash or
> a database lookup, and give a [`PresentedToken`]: the SHA-256 digest of
> the full token text, never the text.
>
> Only the digest is stored. A plain SHA-256 is safe here only because the
> token is 192 random bits: nobody can guess it, so a leaked digest cannot
> be reversed. Never store a password or another human-chosen secret this
> way.
>
> The crate is pure: no I/O and no database dependency. The storage
> contract for Cloudflare D1 and SQLite is in [`sql`]: the schema, and
> each statement with its parameters.
>
> A token can hold [`Permissions`]: names that the product chooses. The
> crate stores them and answers [`sql::ActiveToken::allows`]; the host asks
> before it acts.
>
> Secrets and values have no `Debug` and no `Display`, so they cannot
> reach a log by a format string:
>
> ```compile_fail,E0277
> let new = api_tokens::TokenFormat::new("app_").unwrap().generate().unwrap();
> println!("{new:?}");
> ```
>
> ```compile_fail,E0277
> let new = api_tokens::TokenFormat::new("app_").unwrap().generate().unwrap();
> println!("{new}");
> ```
>
> ```compile_fail,E0277
> let format = api_tokens::TokenFormat::new("app_").unwrap();
> let presented = format.parse("app_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA").unwrap();
> println!("{presented:?}");
> ```
>
> ```compile_fail,E0277
> let digest = api_tokens::TokenDigest::from_hex(&"0".repeat(64)).unwrap();
> println!("{digest:?}");
> ```
>
> ```compile_fail,E0277
> let statement = api_tokens::sql::list("app", "person@example.com").unwrap();
> println!("{:?}", statement.params()[1]);
> ```
>
> ```compile_fail,E0277
> fn show(token: &api_tokens::sql::ActiveToken) { println!("{token:?}"); }
> ```
>
> Modules: `base64url` encodes the random bytes, `format` makes and parses
> tokens, `digest` holds the stored digest and its constant-time compare,
> `header` reads the request headers, `permissions` is the set of names that
> a token holds, `check` validates the host's text
> and numbers, [`sql`] is the storage contract.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 3 relations of parts inside · [`crates/worker-host/Cargo.toml:18`](../../../crates/worker-host/Cargo.toml#L18)

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens("crate api-tokens · library"):::this
  crate__worker_host("crate worker-host · library")
  crate__worker_host --> crate__api_tokens
  classDef this stroke-width:3px
```

## Inside

This part has 7 parts inside, 1 related part outside and 8 relations.

```mermaid
flowchart TB
  crate__worker_host("crate worker-host · library"):::outside
  subgraph crate__api_tokens ["crate api-tokens · library"]
    crate__api_tokens__base64url["module base64url"]
    crate__api_tokens__check["module check"]
    crate__api_tokens__digest["module digest"]
    crate__api_tokens__format["module format"]
    crate__api_tokens__header["module header"]
    crate__api_tokens__permissions["module permissions"]
    crate__api_tokens__sql["module sql"]
  end
  crate__worker_host -.-> crate__api_tokens__sql
  crate__api_tokens__format -.-> crate__api_tokens__base64url
  crate__api_tokens__format -.-> crate__api_tokens__digest
  crate__api_tokens__header -.-> crate__api_tokens__digest
  crate__api_tokens__permissions -.-> crate__api_tokens__check
  crate__api_tokens__sql -.-> crate__api_tokens__check
  crate__api_tokens__sql -.-> crate__api_tokens__digest
  crate__api_tokens__sql -.-> crate__api_tokens__format
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `api-tokens::header`](api-tokens/header.md) · Reads the token of a request from `Authorization: Bearer` (RFC 6750, section 2.1) or `X-API-Key`. · uses 1, used by 0
- [module `api-tokens::permissions`](api-tokens/permissions.md) · The permissions of a token: a checked set of names that the product chooses. · uses 1, used by 0
- [module `api-tokens::sql`](api-tokens/sql.md) · The storage contract for Cloudflare D1 and SQLite. · uses 3, used by 1

### Row 2

- [module `api-tokens::base64url`](api-tokens/base64url.md) · The base64url alphabet of RFC 4648, section 5, without padding. · uses 0, used by 1
- [module `api-tokens::check`](api-tokens/check.md) · Checks of the text and numbers that the host binds. · uses 0, used by 2
- [module `api-tokens::digest`](api-tokens/digest.md) · The stored form of a token: the SHA-256 digest of its full text. · uses 0, used by 3
- [module `api-tokens::format`](api-tokens/format.md) · The token format: a host prefix and 32 base64url characters. · uses 2, used by 1
