---
type: Part
title: "module api-tokens::sql"
description: "The storage contract for Cloudflare D1 and SQLite."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `api-tokens`](../api-tokens.md) › module `api-tokens::sql`

# module `api-tokens::sql`

- Kind: module
- Code: [`crates/api-tokens/src/sql/mod.rs`](../../../../crates/api-tokens/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite.
>
> The crate does no I/O. This module gives the schema ([`SCHEMA`], and
> [`MIGRATION_0_7`] for a database of an earlier release) and every
> statement as a documented constant, and functions that pair a statement
> with its parameters in the right order. A host runs them with its own
> driver: `D1Database::prepare(..).bind(..)` and `batch` on a Worker, or
> SQLx on SQLite. The `api-tokens-sqlite` example runs each one on a real
> SQLite database as a separate unit, as on D1.
>
> The rules that make the contract safe on D1, where each statement or
> batch is one atomic unit and other requests run between units:
>
> 1. **Create** is one statement ([`create`] with [`CreateMode::AtMost`]):
>    the insert counts the active tokens of the principal in its own
>    `WHERE`, so two requests at the same time cannot pass the limit.
>    [`CreateMode::Replace`] is one batch: insert the new token only while
>    the newest active token is the one that the owner saw, then revoke
>    the older active tokens only when the insert happened. Of two
>    `Replace` batches of the same page, the second stores nothing and
>    revokes nothing. [`Create::stored_id`] reads the results of both
>    modes; after an unknown outcome [`Create::find_new`] finds the new
>    token by its digest.
> 2. **Find** ([`find_active`]) looks a token up by app and digest, and
>    the crate compares the stored digest again with `subtle`
>    ([`FindActive::accepted`]). A revoked token is never found.
> 3. **Touch** ([`touch`]) writes "last used" with one guarded `UPDATE`:
>    at most once per [`TouchInterval`] (default one hour), also when
>    requests run at the same time, and never on a revoked token.
> 4. **Revoke** ([`revoke`]) needs the id **and** the principal, so one
>    account cannot revoke the token of another. [`revoke_all`] revokes
>    every active token of a principal. Rows are never deleted.
> 5. **Import** ([`import`]) inserts a digest that another system made
>    with the same rule; a digest that is already stored changes nothing.
> 6. **Permissions** ([`set_permissions`]) are changed by id **and**
>    principal, on an active token only, in one statement.
>
> Time: the host binds `now` in Unix **seconds**, below
> [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
> `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds.
> Integers are all below 2^53, so a JavaScript number holds them exactly.
>
> Parameters are numbered (`?1`, `?2`, ...); each statement uses every
> number from 1 to its parameter count.

## Entry points and pages

None.

## Uses

- [module `api-tokens::check`](check.md) · approximate · 4 relations of parts inside · [`crates/api-tokens/src/sql/create.rs:8`](../../../../crates/api-tokens/src/sql/create.rs#L8)
- [module `api-tokens::digest`](digest.md) · approximate · 2 relations of parts inside · [`crates/api-tokens/src/sql/create.rs:6`](../../../../crates/api-tokens/src/sql/create.rs#L6)
- [module `api-tokens::format`](format.md) · approximate · 1 relation of a part inside · [`crates/api-tokens/src/sql/create.rs:7`](../../../../crates/api-tokens/src/sql/create.rs#L7)

Indirect: 1 more part, through the parts above.

## Used by

- [crate `worker-host`](../worker-host.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/caller.rs:6`](../../../../crates/worker-host/src/caller.rs#L6)

## Neighbours

```mermaid
flowchart TB
  crate__worker_host("crate worker-host · library"):::outside
  crate__api_tokens__check["module check"]
  crate__api_tokens__digest["module digest"]
  crate__api_tokens__format["module format"]
  crate__api_tokens__sql["module sql"]:::this
  crate__worker_host -.-> crate__api_tokens__sql
  crate__api_tokens__sql -.-> crate__api_tokens__check
  crate__api_tokens__sql -.-> crate__api_tokens__digest
  crate__api_tokens__sql -.-> crate__api_tokens__format
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 5 parts inside, 3 related parts outside and 8 relations.

```mermaid
flowchart TB
  crate__api_tokens__check["module check"]:::outside
  crate__api_tokens__digest["module digest"]:::outside
  crate__api_tokens__format["module format"]:::outside
  subgraph crate__api_tokens__sql ["module sql"]
    crate__api_tokens__sql__create["module create"]
    crate__api_tokens__sql__created["module created"]
    crate__api_tokens__sql__lookup["module lookup"]
    crate__api_tokens__sql__manage["module manage"]
    crate__api_tokens__sql__schema["module schema"]
  end
  crate__api_tokens__sql__create -.-> crate__api_tokens__check
  crate__api_tokens__sql__create -.-> crate__api_tokens__digest
  crate__api_tokens__sql__create -.-> crate__api_tokens__format
  crate__api_tokens__sql__create -.-> crate__api_tokens__sql__created
  crate__api_tokens__sql__created -.-> crate__api_tokens__check
  crate__api_tokens__sql__lookup -.-> crate__api_tokens__check
  crate__api_tokens__sql__lookup -.-> crate__api_tokens__digest
  crate__api_tokens__sql__manage -.-> crate__api_tokens__check
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `api-tokens::sql::create`](sql/create.md) · Statements that insert a token: create (with a limit or a guarded replace) and import. · uses 4, used by 0
- [module `api-tokens::sql::lookup`](sql/lookup.md) · Statements for a request with a token: find it, then touch "last used". · uses 2, used by 0
- [module `api-tokens::sql::manage`](sql/manage.md) · Statements for the owner of tokens: list, change permissions and revoke. · uses 1, used by 0
- [module `api-tokens::sql::schema`](sql/schema.md) · The schema of the storage contract. · uses 0, used by 0

### Row 2

- [module `api-tokens::sql::created`](sql/created.md) · The statements of one create and the reader of their results (review 20, L1 and M3). · uses 1, used by 1
