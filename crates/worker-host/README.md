---
type: Guide
title: worker-host
description: The connections of a Cloudflare Worker for the logic crates of this repository, one time — D1 statements and batches, the rate-limit bindings, requests and responses of agent-surface, the caller of a request, and mail with a time limit.
tags: [rust, cloudflare-workers, d1, rate-limit, agents, mail]
---

# worker-host

Maintained by adusingi. AI tools wrote much of the code.

The logic crates of this repository do no I/O. They give a statement, a limit, a request or
a decision, and your Worker must run it. This crate is that part, one time, so that your
product has no copy of it:

| Module | Feature | What it does |
| --- | --- | --- |
| `d1` | `passwordless-auth`, `api-tokens`, `agent-activity`, `forms`, `newsletter`, `stripe-protocol` (both payment crates), or `d1` for your own statements | Runs a statement or a batch on D1: `rows`, `one`, `run`, `batch`. |
| `limits` | `rate-limit` | Counts each level with the rate-limit binding of its name. |
| `surface` | `agent-surface` | A Worker request as a request of `agent-surface`, and its response back. |
| `caller` | `agent-surface`, `api-tokens` and `rate-limit` together | Who sends a request: the limits, the token, "last used". Then `Caller::answer`: the permission of the token, and the tool. |
| `mail` | `mail-delivery` | Sends one prepared email, with a time limit. |

`now`, `method` and `client_address` are always there. No feature is on by default, so your
Worker compiles only what it uses.

This is a **connection crate**: it depends on the `worker` crate (0.9) and runs only in a
Cloudflare Worker. No logic crate of this repository depends on it. On another platform, use
the logic crates with the adapters that their READMEs describe.

## What it guarantees

- **An integer is exact or refused.** D1 gets a JavaScript number, which is exact below
  2^53. A larger integer is an error before anything runs. Text is bound as a string, bytes
  as a `Uint8Array`, and `NULL` as `null`.
- **A batch is all or nothing**, and `run` gives the number of changed rows, because some
  guards of the crates are read from it. A missing number is an error, never "0 rows".
- **A limit that cannot count never says "within".** A missing binding is a failed count.
  The `OnFailure` of the level decides what it means. `Bindings::failed` tells your Worker
  that such a count refused, so that it can answer 503 and not "too many requests".
- **A body above 64 KiB never comes into memory as a whole.** The body is read in pieces and
  the read stops one byte after the limit. `Content-Length` is not used, because it can be
  missing or wrong. `Registry::handle` then answers 413 and runs no tool.
- **The origin comes from your configuration.** `surface::request` takes an `Origin`, never
  the `Host` header. An origin with the default port (`https://example.com:443`) or the port 0
  is an error that says so, because a browser never sends it and your own pages would get a 403. The method is the real one, and a repeated response header stays repeated.
- **A tool that nobody named is closed.** `Caller::answer` refuses a token for each tool that
  is not public and has no permission in your list. The 403 names what is missing.
- **A caller that is refused costs no body.** `surface::request` needs the `Admission`, and
  reads the body only for a caller that may go on. The 401 or 429 goes out at once, in the
  form of the interface. It has no message id, because nobody read the message.
- **The limits and the token come before the body**, in the order of `rate_limit::admit`. A
  malformed, unknown or revoked token is refused; it never becomes an anonymous caller. A
  token that cannot be looked up is an error, and you answer 503.
- **The address of a client comes only from `CF-Connecting-IP`.** Without it, all such
  requests share one key and are limited together. They never run without a limit.
- **Mail ends after 10 seconds**, for the request and the answer together. "Accepted",
  "rejected" and "unknown" stay apart. A redirect is not followed.
- **Errors and log lines name a step, never a value.** `Error` holds no text of the
  database, because such a text can hold a value.

## Use it

1. Add the crate with the features of the logic crates that you use:

   ```toml
   [dependencies]
   worker = { version = "0.9.0", features = ["d1"] }
   worker-host = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<release>", features = ["agent-surface", "api-tokens", "rate-limit"] }
   ```

2. An agent surface with tokens is this handler. `tools` is your registry and its backend,
   and `permission_of` is your list of what each tool needs: `Caller::answer` runs a tool
   only for a token that has the permission (README of `api-tokens`, "Permissions").
   `activity::keep` is the record of what an agent did (README of
   `agent-activity`); leave step 4 out when you do not use it. The whole Worker is
   [`examples/agent-worker`](../../examples/agent-worker), and a test compares this text
   with it:

```rust
use agent_surface::Admission;
use api_tokens::{TokenFormat, sql::TouchInterval};
use rate_limit::{Level, Levels, OnFailure, Period};
use worker::{Context, Env, Request, Response, event};
use worker_host::caller::{Rules, caller};
use worker_host::limits::Bindings;
use worker_host::surface::{self, Origin};

/// The same names, limits and periods as the bindings in `wrangler.jsonc`.
const LEVELS: Levels = Levels {
    outer: Level::new("RATE_LIMIT_OUTER", 30, Period::Sixty, OnFailure::Refuse),
    anonymous: Level::new("RATE_LIMIT_ANONYMOUS", 5, Period::Ten, OnFailure::Refuse),
    token: Level::new("RATE_LIMIT_TOKEN", 20, Period::Sixty, OnFailure::Refuse),
};

/// The permission that each token tool needs. No answer: no token runs it, so a
/// new tool that somebody forgets here is closed.
fn permission_of(tool: &str) -> Option<&'static str> {
    match tool {
        "save_note" => Some("write"),
        "publish_note" => Some("publish"),
        _ => None,
    }
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    let origin = Origin::new(&env.var("APP_ORIGIN")?.to_string())?;
    let format = TokenFormat::new("notes_").map_err(|e| e.to_string())?;
    let db = env.d1("DB")?;
    let rules = Rules {
        app: "notes",
        format: &format,
        levels: &LEVELS,
        touch: TouchInterval::default(),
    };
    // 1. The headers only: the limits and the token, before the body is read.
    let counter = Bindings::new(&env);
    let caller = match caller(&req, &counter, &db, &ctx, &rules).await {
        Ok(caller) => caller,
        Err(step) => {
            worker::console_error!("caller: {step}");
            return Response::error("Try again later.", 503);
        }
    };
    let limited = matches!(caller.admission, Admission::RateLimited { .. });
    if limited && counter.failed() {
        return Response::error("Try again later.", 503);
    }
    // 2. The body, up to 64 KiB, and none for a caller that is refused.
    let request = surface::request(&mut req, &origin, &caller.admission).await?;
    // 3. The permission of the token, then the tool. `None`: another page.
    let notes = tools::Notes::new(env.d1("DB")?, caller.token.as_ref());
    let answer = caller.answer(&tools::REGISTRY, &request, &notes, &[], permission_of);
    match answer.await {
        Some(answer) => {
            // 4. What the agent did, before the reply goes.
            if let (Some(token), Some(report)) = (&caller.token, &answer.report) {
                activity::keep(&db, token, report, notes.target().as_deref()).await;
            }
            Ok(surface::response(answer.response)?)
        }
        None => Response::error("Not found", 404),
    }
}
```

3. Statements run with `d1`. The `Statement` of each logic crate works as it is. An error of
   a logic crate is not a `worker::Error`, so give its text to `?`; the text holds no value:

   ```rust
   use api_tokens::sql::{self, CreateMode};
   use api_tokens::{NewToken, Permissions};
   use serde::Deserialize;
   use worker::D1Database;
   use worker_host::{d1, now};

   #[derive(Deserialize)]
   struct Id {
       id: i64,
   }

   /// Stores a token that may only read, as one transaction, and gives its id.
   /// `None`: the owner has 10 active tokens already.
   async fn store(db: &D1Database, owner: &str, token: &NewToken) -> worker::Result<Option<i64>> {
       let may = Permissions::new(["read"]).map_err(|e| e.to_string())?;
       let most = CreateMode::AtMost(10);
       let create = sql::create("notes", owner, token, "Laptop", &may, most, now());
       let create = create.map_err(|e| e.to_string())?;
       let batch = d1::batch(db, create.statements()).await?;
       let ids: Vec<i64> = batch.rows::<Id>(0)?.iter().map(|row| row.id).collect();
       Ok(create.stored_id(&[&ids]).map_err(|e| e.to_string())?)
   }

   /// `false`: this owner has no active token with this id.
   async fn revoke(db: &D1Database, owner: &str, id: i64) -> worker::Result<bool> {
       let revoke = sql::revoke("notes", owner, id, now()).map_err(|e| e.to_string())?;
       Ok(d1::run(db, &revoke).await? == 1)
   }
   ```

   For a statement of your own, implement `d1::Statement`: the SQL text and its `Param`s. A
   batch can hold statements of more than one type: `&[&change as &dyn Statement, &record]`.

4. Mail. In `ctx.wait_until`, take care of the outcome there, as no person sees it:

   ```rust
   use mail_delivery::{DeliveryOutcome, MailTransport, Message};
   use worker_host::mail;

   /// `Err`: the message could not be prepared, and nothing was sent.
   pub async fn send(transport: &MailTransport, message: &Message) -> worker::Result<DeliveryOutcome> {
       let prepared = transport.prepare(message).map_err(|e| e.to_string())?;
       Ok(mail::send(&prepared).await)
   }
   ```

A test compares each block of this section with `examples/agent-worker`.
[`examples/worker-starter`](../../examples/worker-starter) uses the crate for sign-in, two
forms and a newsletter.

## What the host must do itself

- **Name the permission of each tool**, and run the tools with `Caller::answer`, not with
  `Registry::handle`. `Admission::Allowed` means that the token is active and within its limit,
  nothing more. In a route that is no tool, ask `ActiveToken::allows` yourself.
- Give `surface::request` the admission of `caller`, never one that you wrote.
- Answer 503 for an `Err` of `caller`. Never go on without a caller.
- Keep each `Level` equal to its binding in `wrangler.jsonc`, and choose its `OnFailure`.
- Set the public origin in a variable, and apply the D1 migrations.
- Do not use the body of `surface::request` for a route of your own: a large one is cut, and
  the one of a refused caller is empty.
- After `Error::Run` of a write, ask the database what it holds before you write again. The
  answer can be lost after the write is stored.
- Log the step only. Do not log a request, a header or an email beside it.

## Risks you accept

1. **The text of a database error is gone.** You see "D1: the statement failed" and not
   "no such table". Run the statement with `wrangler d1 execute` to see the reason.
2. **"Last used" can be lost.** It is written beside the reply, in `wait_until`. A failure is
   one log line, and the request does not fail. The write can also happen for a call that the
   permission check refuses after it: the token was used, but the tool did not run.
3. **Requests without `CF-Connecting-IP` refuse each other.** On Cloudflare the edge sets it
   for every request from outside. Under `wrangler dev` a client can write it.
4. **The body limit counts after each piece.** One piece is what the runtime gives at a time,
   so a little more than the limit can be in the memory of the runtime.
5. **The rest of a refused body still travels.** The Worker does not read it, but the client
   can go on to send it. `wrangler dev` reads it before it gives the answer, so there you do
   not see that the answer is early.
6. **The limits of the bindings are approximate** and separate for each Cloudflare location
   (README of `rate-limit`).
7. **A send that is `Unknown` may have arrived.** The crate never sends again.

## Build, test, size

- `cargo test -p worker-host --all-features`: what needs no Worker (the values of each crate,
  the limit of a body, the origin, the order of the decision, the permission of a token over REST, MCP and A2A). The crate also compiles for
  the own computer, only for these checks.
- `python3 examples/agent-worker/scripts/e2e.py`: 102 checks on the local Workers runtime with
  real D1 and real rate-limit bindings. REST, MCP and A2A each with no token, a bad token, a
  token without the permission, a good token, a limit that is reached, a binding that is
  missing, a large body with and without `Content-Length`, a refused caller whose body never
  ends, and the records of `agent-activity`. It needs `worker-build` and
  `npm ci` in `examples/worker-starter`, and no Cloudflare account.
- Measured on 2027-01-01, local, `worker-build` 0.9.0: `examples/worker-starter` with its own
  adapters was 838,335 bytes of Wasm (297,728 with gzip -9). With this crate it is 835,325
  bytes (295,094). CPU time on a deployed Worker is not measured.
