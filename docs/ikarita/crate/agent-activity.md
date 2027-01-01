---
type: Part
title: "crate agent-activity"
description: "A record of what the agents of a person did, and when: checked values and the D1 and SQLite storage contract for insert, list in pages and prune."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `agent-activity`

# crate `agent-activity`

- Kind: crate
- Output: library
- Code: [`crates/agent-activity/src/lib.rs`](../../../crates/agent-activity/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: A record of what the agents of a person did, and when: checked values and the D1 and SQLite storage contract for insert, list in pages and prune.

The doc comment:

> A record of what the agents of a person did, and when, so that the
> person can read it later.
>
> An [`Action`] is one call of a tool by an active token. [`sql::insert`]
> makes its statement, [`sql::list`] and [`sql::list_for_token`] read the
> records of one principal in pages, and [`sql::prune`] removes old ones.
> The crate is pure: no I/O and no dependency. The host runs the SQL.
>
> A record holds no argument and no text of the caller. The only free text
> is the name of the token, which its owner chose, and the short target,
> which the product gives.
>
> Two rules for a value that is wrong:
>
> - **Who and when** (app, principal, token id, time) is never changed. A
>   wrong one is an [`Error`], because a changed one would be a record about
>   another person. These values come from the host and from its token
>   store, so a wrong one is a mistake in the program.
> - **All other text** is never an error. Text that is too long is cut and
>   ends with `…`, and a character that a page must not show becomes `�`.
>   So a strange name or target never loses the record of a real change.
>
> Values have no `Debug`, because a principal can be an email address:
>
> ```compile_fail,E0277
> fn show(action: &agent_activity::Action<'_>) { println!("{action:?}"); }
> ```
>
> ```compile_fail,E0277
> let list = agent_activity::sql::list("app", "person@example.com", None, 20).unwrap();
> println!("{:?}", list.params()[1]);
> ```
>
> ```compile_fail,E0277
> let list = agent_activity::sql::list("app", "person@example.com", None, 20);
> println!("{list:?}");
> ```
>
> Modules: `action` is the record and its effect, `check` holds the two
> rules above, [`sql`] is the storage contract.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `worker-host`](worker-host.md) · exact · Cargo dependency · [`crates/worker-host/Cargo.toml:17`](../../../crates/worker-host/Cargo.toml#L17)

## Neighbours

```mermaid
flowchart TB
  crate__agent_activity("crate agent-activity · library"):::this
  crate__worker_host("crate worker-host · library")
  crate__worker_host --> crate__agent_activity
  classDef this stroke-width:3px
```

## Inside

This part has 3 parts inside, 0 related parts outside and 1 relation.

```mermaid
flowchart TB
  subgraph crate__agent_activity ["crate agent-activity · library"]
    crate__agent_activity__action["module action"]
    crate__agent_activity__check["module check"]
    crate__agent_activity__sql["module sql"]
  end
  crate__agent_activity__sql -.-> crate__agent_activity__check
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-activity::action`](agent-activity/action.md) · The record of one call, as the host gives it. · uses 0, used by 0
- [module `agent-activity::sql`](agent-activity/sql.md) · The storage contract for Cloudflare D1 and SQLite. · uses 1, used by 0

### Row 2

- [module `agent-activity::check`](agent-activity/check.md) · The two rules for a value: who and when is refused, other text is kept. · uses 0, used by 1
