---
type: Guide
title: "agent-worker"
description: A Cloudflare Worker in Rust that agents use over REST, MCP and A2A, with tokens, permissions, rate limits and a record of each action on D1; what to copy from it, the path of one call, and the command that tests it on the local Workers runtime.
tags: [rust, cloudflare-workers, d1, agents, mcp, a2a, tokens, rate-limit, example]
---

# agent-worker

Maintained by adusingi. AI tools wrote much of the code.

A small app with notes. An agent can list the notes, save one and publish one. It shows how the
crates for agents work together, and it is the test of
[`worker-host`](../../crates/worker-host/README.md) on the Workers runtime.

**Do not deploy this Worker.** It has routes for the test only (`/checks/…`) that have no sign-in.
For a new product, copy [`worker-starter`](../worker-starter/README.md) and add the marked code of
this example.

## The path of one call

Each tool is defined one time, in `src/tools.rs`. The same tool then answers over REST, MCP and A2A.

1. **Limits and token.** The Worker reads the headers only. A caller with too many calls or with a
   bad token is refused here, before its body is read.
2. **Body.** At most 64 KiB.
3. **Permission.** Each tool that changes something needs its own permission: `write` to save a
   note, `publish` to publish one. A tool that is not in the list of permissions is closed.
4. **Record.** The Worker keeps what the agent did, with the name of its token, before the answer
   goes out. A call without a valid token leaves no record.

| Caller | List the notes | Save a note | Publish a note |
| --- | --- | --- | --- |
| No token | yes | no (401) | no (401) |
| Token without a permission | yes | no (403) | no (403) |
| Token with `write` | yes | yes | no (403) |
| Token with `publish` | yes | no (403) | yes |

## What to copy

| File | Content | Copy it? |
| --- | --- | --- |
| `src/lib.rs` | The path above. The code between `README use: begin` and `README use: end` is the example in the README of `worker-host`. | Yes, without the `/checks/` lines |
| `src/tools.rs` | The list of tools and their work on D1 | As a model |
| `src/activity.rs` | The record of what an agent did | Yes |
| `migrations/` | The tables for tokens, notes and the record | 0001 and 0003 |
| `wrangler.jsonc` | The database and the three rate limits. The names and numbers are the same as in `src/lib.rs`. | The bindings |
| `src/checks.rs`, `src/steps.rs`, `scripts/` | The test, and small examples for the READMEs | No |

Choose your own token prefix (here `notes_`), application name and `APP_ORIGIN`.

## Run the test

You need Rust with the `wasm32-unknown-unknown` target, `cargo install worker-build@^0.9`,
Node.js 22 or later and Python 3. No Cloudflare account is needed, and nothing is deployed.

```sh
(cd examples/worker-starter && npm ci)            # Wrangler, with a pinned version
python3 examples/agent-worker/scripts/e2e.py      # all parts
python3 examples/agent-worker/scripts/e2e.py database mail   # only these parts
```

The script starts the Worker with `wrangler dev` on port 8791 (`E2E_PORT` changes it), with a new
local database each time. It writes only under `.wrangler/e2e`.

## What this does not prove

The test uses the local Workers runtime. It does not show the computer time, the rate limits or
the database of a deployed Worker.
