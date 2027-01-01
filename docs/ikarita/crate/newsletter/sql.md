---
type: Part
title: "module newsletter::sql"
description: "The storage contract for Cloudflare D1 and SQLite."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `newsletter`](../newsletter.md) › module `newsletter::sql`

# module `newsletter::sql`

- Kind: module
- Code: [`crates/newsletter/src/sql/mod.rs`](../../../../crates/newsletter/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite.
>
> The crate does no I/O. This module gives the schema ([`SCHEMA`]) and
> each statement as a documented constant, and functions that pair a
> statement with its parameters in the right order. A host runs them with
> its own driver: `D1Database::prepare(..).bind(..)` and `batch` on a
> Worker, or SQLx on SQLite. The `newsletter-sqlite` example runs each one
> on a real SQLite database, with requests at the same time.
>
> 1. **Subscribe** ([`subscribe`]) is ONE statement ([`SUBSCRIBE`]): an
>    insert, or an update of a pending or unsubscribed row of the same
>    inbox, only while the send limits of the inbox allow a new
>    confirmation email. A confirmed inbox and a refused repeat write
>    nothing. [`Subscribe::decide`] gives the token only when the row was
>    written.
> 2. **Confirm page** ([`confirm_page`], [`CONFIRM_PAGE`]) reads the row
>    of a link for the `GET` and writes nothing: ask, "already
>    confirmed", or "this link does not work".
> 3. **Confirm** ([`confirm`]) is ONE batch of two statements
>    ([`CONFIRM`], [`FIND_CONFIRMED`]), only for a `POST`, with the name
>    and the consent version of that `POST`. [`Confirm::decide`] tells
>    "confirmed now", "already confirmed" and "this link does not work"
>    apart.
> 4. **Unsubscribe** ([`unsubscribe`]) is ONE batch of two statements
>    ([`UNSUBSCRIBE`], [`FIND_UNSUBSCRIBED`]), only for a `POST`.
>    [`Unsubscribe::decide`] tells "now", "before" and "no such
>    subscription any more" apart.
> 5. **Care**: [`confirmed_page`] reads the confirmed subscribers in pages
>    by id; [`count_by_state`] counts a list in one statement;
>    [`forget`] deletes one address from every list; [`prune`] deletes
>    pending rows after 30 days (never a row that was unsubscribed). Run
>    the prune from a cron trigger.
>
> Time: the host binds `now` in Unix **seconds**, below
> [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
> `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds.
> Integers are all below 2^53, so a JavaScript number holds them exactly.
> Parameters are numbered (`?1`, `?2`, ...); each statement uses every
> number from 1 to its parameter count.

## Entry points and pages

None.

## Uses

- [module `newsletter::keys`](keys.md) · approximate · 1 relation of a part inside · [`crates/newsletter/src/sql/subscribe.rs:4`](../../../../crates/newsletter/src/sql/subscribe.rs#L4)
- [module `newsletter::subscription`](subscription.md) · approximate · 3 relations of parts inside · [`crates/newsletter/src/sql/care.rs:6`](../../../../crates/newsletter/src/sql/care.rs#L6)

Indirect: 2 more parts, through the parts above.

## Used by

- [crate `worker-host`](../worker-host.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:92`](../../../../crates/worker-host/src/d1/statement.rs#L92)
- [module `newsletter::email`](email.md) · approximate · `use` line · [`crates/newsletter/src/email.rs:9`](../../../../crates/newsletter/src/email.rs#L9)
- [module `newsletter::link`](link.md) · approximate · `use` line · [`crates/newsletter/src/link.rs:18`](../../../../crates/newsletter/src/link.rs#L18)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__worker_host("crate worker-host · library"):::outside
  crate__newsletter__email["module email"]
  crate__newsletter__keys["module keys"]
  crate__newsletter__link["module link"]
  crate__newsletter__sql["module sql"]:::this
  crate__newsletter__subscription["module subscription"]
  crate__worker_host -.-> crate__newsletter__sql
  crate__newsletter__email -.-> crate__newsletter__sql
  crate__newsletter__link -.-> crate__newsletter__sql
  crate__newsletter__sql -.-> crate__newsletter__keys
  crate__newsletter__sql -.-> crate__newsletter__subscription
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 6 parts inside, 2 related parts outside and 5 relations.

```mermaid
flowchart TB
  crate__newsletter__keys["module keys"]:::outside
  crate__newsletter__subscription["module subscription"]:::outside
  subgraph crate__newsletter__sql ["module sql"]
    crate__newsletter__sql__care["module care"]
    crate__newsletter__sql__confirm["module confirm"]
    crate__newsletter__sql__confirm_Upage["module confirm_page"]
    crate__newsletter__sql__schema["module schema"]
    crate__newsletter__sql__subscribe["module subscribe"]
    crate__newsletter__sql__unsubscribe["module unsubscribe"]
  end
  crate__newsletter__sql__care -.-> crate__newsletter__subscription
  crate__newsletter__sql__confirm -.-> crate__newsletter__subscription
  crate__newsletter__sql__confirm_Upage -.-> crate__newsletter__sql__confirm
  crate__newsletter__sql__confirm_Upage -.-> crate__newsletter__subscription
  crate__newsletter__sql__subscribe -.-> crate__newsletter__keys
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `newsletter::sql::care`](sql/care.md) · The statements to send and to care for a list: the confirmed subscribers in pages, the counts by state, the forget of one address, and the prune of old pending rows. · uses 1, used by 0
- [module `newsletter::sql::confirm_page`](sql/confirm_page.md) · The read of the confirm page (`GET`): it changes nothing, and it tells the page at once whether to ask, to say "already confirmed", or to say that the link does not work. · uses 2, used by 0
- [module `newsletter::sql::schema`](sql/schema.md) · The schema of the storage contract. · uses 0, used by 0
- [module `newsletter::sql::subscribe`](sql/subscribe.md) · The subscribe statement, and the reader of its result. · uses 1, used by 0
- [module `newsletter::sql::unsubscribe`](sql/unsubscribe.md) · The unsubscribe batch, and the reader of its results. · uses 0, used by 0

### Row 2

- [module `newsletter::sql::confirm`](sql/confirm.md) · The confirm batch, its policy, and the reader of its results. · uses 1, used by 1
