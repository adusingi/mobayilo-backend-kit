---
type: Guide
title: agent-activity
description: A record of what the agents of a person did, and when, for Rust and Cloudflare Workers — checked values and the D1 and SQLite storage contract for insert, list in pages and prune, with no argument and no text of the caller.
tags: [rust, agents, activity, audit, cloudflare-workers, d1, sqlite]
---

# agent-activity

Maintained by adusingi. AI tools wrote much of the code.

When an agent acts for a person, the person must be able to see what it did. This crate
keeps one record for each action: when, with which token, which tool, over which interface,
with which outcome, and about what. The product shows the records to the owner.

The crate is pure: no I/O and no dependency. It gives the exact SQL for Cloudflare D1 and
SQLite, and the host runs it. It builds for `wasm32-unknown-unknown`.

## What it guarantees

- **No argument and no text of the caller.** A record has the fields of `Action` and nothing
  else. The only free text is the name of the token, which the owner chose, and a short
  target, which the product gives.
- **A strange text never loses a record.** A token name, tool, interface, outcome or target
  that is too long is cut and ends with `…`. A control character, a line separator or a mark
  that turns the direction of text becomes `�`. The limits are 100 bytes for the name, 500 for
  the target and 128 for the others. A name from `api-tokens` is not cut, except when characters in it are replaced: `�` can have
  more bytes than the character before it.
- **Who and when is never changed.** A wrong app, principal, token id or time is an error,
  because a changed one would be a record about another person. The values of an `ActiveToken`
  always pass, so such an error is a mistake in the program.
- **One principal never sees or removes the record of another.** Each list needs the app and
  the principal. The list of one token needs them too, so the id of a token of another person
  gives nothing.
- **A page does not move.** The cursor is the id of the last row, not a number of rows. New
  records do not repeat a row and do not hide one.
- **A page reads only its own rows.** 20 rows cost 20 row reads on D1, also in a large table.
- **A prune is bounded:** at most 1,000 rows in one run.
- **Values have no `Debug`**, and no error holds a value.

## Use it

1. Put `sql::SCHEMA` in a D1 migration.

2. Say what each tool does, and make the record from three things: the `ActiveToken` of
   `api-tokens`, the `Report` of `agent-surface`, and the target. `REGISTRY` is your registry,
   and [`worker-host`](../worker-host/README.md) (feature `agent-activity`) runs the statement:

```rust
use agent_activity::{Action, Effect, sql};
use agent_surface::Report;
use api_tokens::sql::ActiveToken;
use worker::D1Database;
use worker_host::d1;

/// What a tool does. The registry knows if it writes. Only the product knows
/// that other people can see the result. `None`: no tool of the registry.
fn effect_of(tool: &str) -> Option<Effect> {
    let tool = REGISTRY.tool(tool)?;
    Some(match tool.name {
        "publish_note" => Effect::Publish,
        _ if tool.effects.read_only => Effect::Read,
        _ => Effect::Change,
    })
}

/// The record of one call. `None`: this product does not keep it.
pub fn action<'a>(
    token: &'a ActiveToken,
    report: &'a Report,
    target: Option<&'a str>,
    now: i64,
) -> Option<Action<'a>> {
    let effect = effect_of(report.call).filter(|effect| *effect != Effect::Read)?;
    Some(Action {
        app: "notes",
        principal: token.principal(),
        at: now,
        token_id: token.id(),
        token_name: token.name(),
        tool: report.call,
        interface: report.interface.as_str(),
        outcome: report.outcome,
        effect,
        target,
    })
}

/// Keeps the record of one call. The action already happened, so a failure is
/// one log line and the reply goes out.
pub async fn keep(db: &D1Database, token: &ActiveToken, report: &Report, target: Option<&str>) {
    let Some(action) = action(token, report, target, worker_host::now()) else {
        return;
    };
    let kept = match sql::insert(&action) {
        Ok(insert) => d1::run(db, &insert).await.map_err(|e| e.to_string()),
        Err(error) => Err(error.to_string()),
    };
    if let Err(step) = kept {
        worker::console_error!("activity: {step}");
    }
}
```

3. Call `keep` **after the tool and before the reply**, and wait for it:

   ```rust
   if let (Some(token), Some(report)) = (&caller.token, &answer.report) {
       activity::keep(&db, token, report, notes.target().as_deref()).await;
   }
   ```

   `caller.token` is there only for an active token within its limit. The target is what the
   tool of the product wrote down, for example `note:12`.

4. Show the records to the signed-in owner. `before` is `None` for the first page, and then
   the `id` of the last row:

   ```rust
   // `limit`: the rows of one page, for example 20. `token`: only this token.
   let page = match token {
       Some(token) => sql::list_for_token("notes", principal, token, before, limit),
       None => sql::list("notes", principal, before, limit),
   };
   let page = page.map_err(|e| e.to_string())?;
   ```

   `d1::rows::<Row>(&db, &page)` runs it, with a `Row` of your own that has the columns you show.

5. Remove old records from a cron trigger. When it removes as many as its limit, there can be more:

   ```rust
   /// Removes at most 1,000 records that are older than 90 days.
   async fn prune(db: &D1Database) -> worker::Result<usize> {
       let before = worker_host::now() - 90 * 86_400;
       let prune = agent_activity::sql::prune("notes", before, 1_000).map_err(|e| e.to_string())?;
       Ok(d1::run(db, &prune).await?)
   }
   ```

[`examples/agent-worker`](../../examples/agent-worker) is the whole Worker. Its tests compare
the code above with it and run it on the local Workers runtime.

## Which calls to keep

The crate stores what you give it. We recommend:

| Call | Keep it? | Why |
| --- | --- | --- |
| Change or publish, `ok` | Yes | This is what the owner asks about. |
| Change or publish that failed | Yes | The tool can have done a part of its work before the error. |
| Change or publish that was refused (`forbidden`) | Yes | An agent that tries to publish without the permission is useful to see. |
| Read | No | Many rows, and they hide the important ones. |
| A call without an active token | **Never** | Nobody owns it, and a stranger could fill your table. |
| A call over the rate limit | No | The limit must also protect the table. `caller` gives no token for it. |

**Publish** means that other people can see the result: a page goes live, a message is sent.
The `Effects` of a tool do not say this, so only the product can. When you are not sure, say
`Publish`.

## The order of the action and its record

**The default: the action first, then the record, then the reply.** The record is written and
awaited, not put in `wait_until`, so that an agent that has its answer also has its record. When
the record fails, the action already happened. So the reply stays the same and the failure is
one log line. An error here would make the agent do the action again.

**No change without a record:** put both in one D1 batch, inside the tool. Then both are stored
or none:

```rust
// `change` is a statement of the product, `record` is `sql::insert(&action)?`.
let batch = d1::batch(db, &[&change as &dyn Statement, &record]).await?;
```

- Choose the id of the new row before the batch, because the record needs it as its target.
- Write the outcome `ok` in the batch. Then call `keep` only when `report.outcome` is not `ok`:
  a call without the permission never reaches the batch, and a batch that fails stores nothing.
  Without this `keep` the owner does not see these calls. When only the answer of D1 is lost,
  the owner can see both records, `ok` and the error.
- A change that finds no row is not an error for D1, so its record is stored with `ok`. Use the
  batch for a change that stores a row or fails, or look for the row before it.
- A batch covers D1 only. It cannot undo an email or a request to another service.

## What the host must do itself

- Take the principal of a list from the signed-in session, never from the request. The cursor
  and the token id can come from the request.
- Write a record only for an active token, and only with the tool name of the registry.
- Give a target that the product made, for example an id. Never a title, a message or another
  text of the caller. Give no secret link: the owner page shows it, and a backup keeps it.
- Escape the texts in HTML, and make a link only from a target that you know.
- Limit the requests of each token (`rate-limit`). A token can write one record for each
  request, also for a refused one.
- Run the prune, and run it again while it removes as many rows as its limit. Choose how long
  the records stay, and tell your users.
- Remove the records of an account that closes: `sql::prune_principal` with
  `LATEST_UNIX_SECONDS - 1`, until it removes fewer rows than the limit.
- Log the step of a failure only, never the record.

## Risks you accept

1. **With the default order, an action can have no record.** The Worker can stop, or D1 can
   fail, between the two. One log line tells you about the second case only. Use the batch when
   this is not acceptable.
2. **The record is as true as the product.** A tool that the product calls a change, and that
   publishes, is stored as a change.
3. **It is not proof against the owner of the database.** Everybody who can write to D1 can
   change or remove a record.
4. **The holder of a token can fill the table** up to its rate limit. At 20 requests each
   minute this is 28,800 records each day, and these records push the others down the list.
5. **A refused call has no target,** because the tool did not run. The owner sees that the agent
   tried to publish, and not what.
6. **A target that is cut is not the whole target.** It ends with `…`. Do not make a link from it.
7. **The time is the clock of the Worker.** The order of a list is the order of the writes.
8. **`rest`, `utcp` and `cli` are the word of the client,** from its header `X-Agent-Surface`.
   Every holder of the token can write it. `mcp` and `a2a` come from the path of the call.
9. **A call that is too large has a record over REST only** (`payload_too_large`). Over MCP and
   A2A its tool is in the body, and nobody reads that body. The tool never ran.
10. **Each record costs more than one written row on D1,** because each of the three indexes
   counts too.

## Build, test, size

- `cargo test -p agent-activity`: each statement on real SQLite, the plan of each statement
  with no statistics and with 200,000 rows, and two apps and principals that must not see each
  other.
- `cargo clippy -p agent-activity --lib --target wasm32-unknown-unknown -- -D warnings`
- `python3 examples/agent-worker/scripts/e2e.py activity`: the way from a call over REST, MCP and
  A2A to the page of the owner, on the local Workers runtime with D1, and the number of rows
  that a page reads.
- The time on a deployed Worker is not measured.
