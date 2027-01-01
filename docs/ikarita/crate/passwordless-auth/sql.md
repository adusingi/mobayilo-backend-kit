---
type: Part
title: "module passwordless-auth::sql"
description: "The storage contract for Cloudflare D1 and SQLite."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::sql`

# module `passwordless-auth::sql`

- Kind: module
- Code: [`crates/passwordless-auth/src/sql/mod.rs`](../../../../crates/passwordless-auth/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite.
>
> The crate does no I/O. This module gives the schema ([`SCHEMA`]) and every
> statement as a documented constant, and functions that pair a statement
> with its parameters in the right order. A host runs them with its own
> driver: `D1Database::prepare(..).bind(..)` and `batch` on a Worker, or a
> SQLite transaction. The `passwordless-sqlite` example runs each one on a
> real SQLite database, and models D1 (no interactive transaction).
>
> The rules that make the contract safe, also on D1, where each statement
> or batch is one atomic unit and other requests run between units:
>
> 1. **Issue** is one batch ([`issue`]): the send limit, the supersede and
>    the insert. A refused send issues nothing; past the code cap the
>    challenge accepts the link only.
> 2. **Reserve, then compare.** A proof is compared only on a
>    [`crate::Reservation`], and only [`Reserve::reserved`] makes one, from
>    the row of a guarded `UPDATE … SET attempts = attempts + 1 … WHERE
>    attempts < attempt_limit … RETURNING` ([`reserve_code`],
>    [`reserve_link`]). Each slot is one increment that no statement takes
>    back, so at most `attempt_limit` proofs are ever compared. The browser
>    binding is in the `WHERE` clause, so a proof from another browser is
>    never compared. A link reserves only with the one-time nonce of the
>    newest confirm page of the same browser ([`open_confirm`],
>    [`LinkConfirmation`]), so a forged cross-site `POST` reserves nothing.
> 3. **Redeem** is one atomic batch ([`redeem`]): the claim, then the
>    session insert and its cause, which select the claim that the first
>    statement wrote, so they do nothing when the claim fails.
> 4. **One refusal.** No reservation, a wrong proof and a lost claim all
>    give the same reply.
>
> 5. **Sign-out retires** a session ([`retire_session`]); it never
>    deletes one. "Sign out everywhere" ([`retire_principal_sessions`]) is
>    one batch that retires every session of the principal and consumes
>    its open challenges.
>
> Time: the host binds `now` in Unix **seconds**, below
> [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
> `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds. The
> redeem claim, the expiry of the new session (the clock of the database
> plus a [`crate::SessionLifetime`]) and the sign-out read the time of the
> database instead, so a delayed batch cannot use a stale clock.
>
> Parameters are numbered (`?1`, `?2`, ...); each statement uses every
> number from 1 to its parameter count.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::issue`](issue.md) · approximate · 3 relations of parts inside · [`crates/passwordless-auth/src/sql/confirm.rs:112`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L112)
- [module `passwordless-auth::limits`](limits.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/sends.rs:4`](../../../../crates/passwordless-auth/src/sql/sends.rs#L4)
- [module `passwordless-auth::random`](random.md) · approximate · 2 relations of parts inside · [`crates/passwordless-auth/src/sql/confirm.rs:7`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L7)
- [module `passwordless-auth::request`](request.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/confirm.rs:8`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L8)
- [module `passwordless-auth::reservation`](reservation.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/reserve.rs:6`](../../../../crates/passwordless-auth/src/sql/reserve.rs#L6)
- [module `passwordless-auth::web`](web.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/confirm.rs:10`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L10)

Indirect: 1 more part, through the parts above.

## Used by

- [crate `worker-host`](../worker-host.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:104`](../../../../crates/worker-host/src/d1/statement.rs#L104)

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 6 parts inside, 6 related parts outside and 10 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `passwordless-auth::sql::challenge`](sql/challenge.md) · Statements for the challenge life cycle and the signed-in session. · uses 1, used by 0
- [module `passwordless-auth::sql::confirm`](sql/confirm.md) · The confirm step of a link: a one-time nonce binds the `POST` to the `GET` of the same browser (review 08, finding A1). · uses 4, used by 0
- [module `passwordless-auth::sql::reserve`](sql/reserve.md) · The reservation statements: count one attempt before any comparison. · uses 3, used by 0
- [module `passwordless-auth::sql::schema`](sql/schema.md) · The schema of the storage contract. · uses 0, used by 0
- [module `passwordless-auth::sql::session`](sql/session.md) · Statements for the signed-in session: the check and the sign-out. · uses 0, used by 0

### Row 2

- [module `passwordless-auth::sql::sends`](sql/sends.md) · Statements for the send limits and for housekeeping. · uses 2, used by 1
