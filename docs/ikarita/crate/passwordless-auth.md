---
type: Part
title: "crate passwordless-auth"
description: "Passwordless sign-in challenges: a six-digit code and a link token, kept only as keyed digests, compared only on a reserved attempt, with the D1 and SQLite storage contract."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `passwordless-auth`

# crate `passwordless-auth`

- Kind: crate
- Output: library
- Code: [`crates/passwordless-auth/src/lib.rs`](../../../crates/passwordless-auth/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Passwordless sign-in challenges: a six-digit code and a link token, kept only as keyed digests, compared only on a reserved attempt, with the D1 and SQLite storage contract.

The doc comment:

> Pure passwordless challenge issuance and proof comparison.
>
> This crate generates a six-digit code, an independent 256-bit link token
> and a pending-session token for the asking browser, while retaining only
> keyed digests in [`ChallengeRecord`]. Only a send decision
> ([`IssuedChallenge::decide`]) releases the secrets. A proof is compared only
> on a reserved attempt ([`Reservation`]): the host first runs a guarded
> `UPDATE` that counts the attempt, then [`evaluate`] compares, then one
> atomic batch consumes the challenge and creates the session. So at most
> the attempt limit of proofs is ever compared for one challenge, also on
> Cloudflare D1, which has no interactive transaction. A link signs in only
> through a confirm page whose one-time nonce binds the `POST` to the
> browser that opened it.
>
> The crate is pure: no I/O and no database dependency. The storage
> contract for D1 and SQLite is in [`sql`]: the schema, and each statement
> with its parameters. [`SendLimits`] is the fail-closed policy for sign-in
> emails, and it is part of the issue batch.
>
> Modules: `keys` derives keys and computes digests, `random` generates the
> secrets, `record` holds the policy and the new row, `issue` creates a
> challenge, `reservation` holds a reserved attempt, `evaluate` compares a
> proof, `session` hashes tokens, checks CSRF state and bounds the session
> lifetime, `web` makes the cookie headers and checks the origin of a
> form, `request` parses the raw query, form and `Cookie` header of the
> confirm step, `limits` decides
> whether an email may be sent, [`sql`] is the storage contract.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/worker-host/Cargo.toml:24`](../../../crates/worker-host/Cargo.toml#L24)

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth("crate passwordless-auth · library"):::this
  crate__worker_host("crate worker-host · library")
  crate__worker_host --> crate__passwordless_auth
  classDef this stroke-width:3px
```

## Inside

This part has 11 parts inside, 1 related part outside and 14 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `passwordless-auth::evaluate`](passwordless-auth/evaluate.md) · Pure proof comparison on a reserved attempt. · uses 3, used by 0
- [module `passwordless-auth::record`](passwordless-auth/record.md) · The challenge policy and the new challenge row. · uses 0, used by 0
- [module `passwordless-auth::session`](passwordless-auth/session.md) · Browser-session helpers: the stored form of a token, the CSRF check and the lifetime of a signed-in session. · uses 0, used by 0
- [module `passwordless-auth::sql`](passwordless-auth/sql.md) · The storage contract for Cloudflare D1 and SQLite. · uses 6, used by 1

### Row 2

- [module `passwordless-auth::reservation`](passwordless-auth/reservation.md) · A reserved attempt: the only input from which a proof is compared. · uses 2, used by 2

### Row 3

- [module `passwordless-auth::issue`](passwordless-auth/issue.md) · Challenge issuance: random code, link token, identifier and the pending session of the asking browser. · uses 2, used by 2
- [module `passwordless-auth::keys`](passwordless-auth/keys.md) · Key derivation and keyed digests (RustCrypto `hkdf`, `hmac`, `sha2`). · uses 0, used by 2
- [module `passwordless-auth::limits`](passwordless-auth/limits.md) · The fail-closed policy for sign-in emails: per address and client, per client, per network, and per address and principal, per hour and per day, and the ration of emails that carry a code (review 10, finding M1). · uses 0, used by 1
- [module `passwordless-auth::random`](passwordless-auth/random.md) · Secret generation from the platform random source (`getrandom`). · uses 0, used by 4
- [module `passwordless-auth::request`](passwordless-auth/request.md) · Parsing of the raw request parts of the link confirm flow (review 10, finding L3): the query string of the `GET`, the form body of the `POST` (`application/x-www-form-urlencoded`) and the `Cookie` header. · uses 0, used by 1
- [module `passwordless-auth::web`](passwordless-auth/web.md) · Browser-facing helpers: the cookie headers of the sign-in flow and the same-origin check of its forms. · uses 0, used by 1
