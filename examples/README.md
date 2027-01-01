---
type: Guide
title: "Examples"
description: The list of the working examples of this repository, with what each one shows, if you can copy it or if it is only a test, and the command that runs it.
tags: [rust, cloudflare-workers, d1, sqlite, example]
---

# Examples

Maintained by adusingi. AI tools wrote much of the code.

**Start with [`worker-starter`](worker-starter/README.md)** if you make a new product. Read
[`agent-worker`](agent-worker/README.md) if agents must use your product.

| Example | What it shows | Use it to |
| --- | --- | --- |
| [`worker-starter`](worker-starter/README.md) | A Cloudflare Worker with sign-in by email, a session, a protected page, a contact form and a newsletter | **Copy the folder** |
| [`agent-worker`](agent-worker/README.md) | A Worker that agents use over REST, MCP and A2A, with tokens, permissions, rate limits and a record of each action | **Copy the marked code**, not the folder |
| [`files.rs`](../crates/cli-base/examples/files.rs) of `cli-base` | A command line with one command that you write | Copy the marked code |
| [`catalog.rs`](../crates/agent-cli/examples/catalog.rs) of `agent-cli` | A command line made from a list of tools | Copy the marked code |
| [`api-tokens-sqlite`](api-tokens-sqlite/src) | The SQL of `api-tokens` on SQLite | Read the order of the statements |
| [`forms-sqlite`](forms-sqlite/src) | The SQL of `forms` on SQLite | Read the order of the statements |
| [`newsletter-sqlite`](newsletter-sqlite/src) | The SQL of `newsletter` on SQLite | Read the order of the statements |
| [`passwordless-sqlite`](passwordless-sqlite/src) | The SQL of `passwordless-auth` on SQLite | Read the order of the statements |
| [`payments-sqlite`](payments-sqlite/src) | The SQL of `topup-payments` and `subscription-payments` on SQLite | Read the order of the statements |
| [`sign-in-bench`](sign-in-bench/src) | The time that each sign-in route uses for computing | Measure |

## The SQLite examples

The crates give SQL and decisions. They do not connect to a database. Each SQLite example is a
small host that runs the SQL of one crate with SQLx. Each statement runs alone, as on D1, and the
tests send requests at the same time. Use them as a model when your database is not D1. For a
Worker with D1, use [`worker-host`](../crates/worker-host/README.md).

## Run them

Run these commands at the root of the repository. No account is needed.

```sh
cargo test -p api-tokens-sqlite          # the same for each SQLite example
cargo run --release -p sign-in-bench
cargo run -p cli-base --example files -- list --help
cargo run -p agent-cli --example catalog -- --help
python3 examples/agent-worker/scripts/e2e.py   # first read its README
```

`worker-starter` is a workspace of its own. Its README has the commands.
