---
type: Map
title: "Map of this repository"
description: "The map of the architecture of this repository, made from its code by ikarita."
x-ikarita-format: "1"
x-ikarita-version: "0.1.0-alpha.67"
---

# Map of this repository

ikarita writes the files in this folder from the code, at each commit. Do not edit them by hand. To write them again, run `ikarita map`. Each part has a page. This page shows the parts at the top of the repository.

## What the map did not look for

- Python files outside a Python project
  - [`crates/agent-surface/conformance/check.py`](../../crates/agent-surface/conformance/check.py)
  - [`site/build.py`](../../site/build.py)
- Rust code inside macro calls
- Rust relations through a re-export, a glob import or a method call
- UTCP entry points
- a static folder that a configuration of the framework moves
- calls over the network with no fixed address or path in the code
- calls through a trait
- clap commands made with the builder API
- entry points of frameworks with no pattern
- environment variables with a name that is not a fixed text
  - [`crates/cli-base/src/machine.rs:131`](../../crates/cli-base/src/machine.rs#L131)
- outside services and databases that no package of the catalog names
- pages that show a content folder through more than 6 steps, or with no line of the map
- services at an address that the code gives to a function of its own, which sends the request
- services that the code reaches by an address from configuration or a variable
- static folders of Rust code in a library other than tower-http, Actix, Rocket, Warp, rust-embed and include_dir
- tests, examples, benchmarks and build scripts
- the path of a request through the code
- the tables of a database, and the code that reads or writes them
- which Rust code a cfg condition or a feature turns off
- worker::Router routes that are not in one chain from Router::new

## Languages that the map cannot read

- Shell: 10 files

## Descriptions

6 of 205 parts have no description.

The description of a part is its entry in `docs/ikarita/descriptions/`, else its doc comment in the code.

- [JavaScript file `site/static/site.js`](js-app/site/static/site~2ejs.md) · [`site/static/site.js`](../../site/static/site.js)
- [folder `site/static`](js-app/site/static.md) · [`site/static/site.js`](../../site/static/site.js)
- [module `worker-host::d1::statement::auth`](crate/worker-host/d1/statement/auth.md) · [`crates/worker-host/src/d1/statement.rs:102`](../../crates/worker-host/src/d1/statement.rs#L102)
- [module `worker-host::d1::statement::forms_sql`](crate/worker-host/d1/statement/forms_sql.md) · [`crates/worker-host/src/d1/statement.rs:79`](../../crates/worker-host/src/d1/statement.rs#L79)
- [module `worker-host::d1::statement::newsletter_sql`](crate/worker-host/d1/statement/newsletter_sql.md) · [`crates/worker-host/src/d1/statement.rs:90`](../../crates/worker-host/src/d1/statement.rs#L90)
- [module `worker-host::d1::statement::tokens`](crate/worker-host/d1/statement/tokens.md) · [`crates/worker-host/src/d1/statement.rs:68`](../../crates/worker-host/src/d1/statement.rs#L68)

## The top of the repository

The top of the repository has 18 parts and 16 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle. The data stores and the outside services are in the last rows.

### Row 1

- [crate `agent-cli`](crate/agent-cli.md) · library · The command line of an agent-surface registry: one command for each tool, with typed flags, --dry-run, a question before a dangerous call, tables and the exact command for the next page. On top of cli-base. · uses 2, used by 0
- [crate `passwordless-email`](crate/passwordless-email.md) · library · Bounded rendering of the passwordless sign-in email (subject, text, HTML), with no I/O. · uses 0, used by 0
- [crate `subscription-payments`](crate/subscription-payments.md) · library · Runtime-neutral Stripe monthly-subscription checkout and lifecycle decisions. · uses 1, used by 0
- [crate `topup-payments`](crate/topup-payments.md) · library · Runtime-neutral lifecycle contracts for one-time Stripe credit top-ups. · uses 1, used by 0
- [crate `worker-host`](crate/worker-host.md) · library · The connections of a Cloudflare Worker for the logic crates of this repository: D1, the rate-limit bindings, the requests and the callers of agent-surface, and mail. · uses 8, used by 0
- [Node.js program `crates/agent-surface/conformance`](js-app/crates-agent~2dsurface-conformance.md) · The official MCP TypeScript client against the example server of agent-surface. · uses 0, used by 0

### Row 2

- [website `site`](js-app/site.md) · Deploy tool for the static site in dist/ (built by build.py). · uses 0, used by 0

### Row 3

- [crate `forms`](crate/forms.md) · library · Public forms with spam protection: fields checked by one definition, accessible HTML without JavaScript, a signed stamp, a trap field, a link limit, one guarded SQL statement for one send per stamp and the daily limits, and an optional Turnstile check. · uses 2, used by 1
- [crate `newsletter`](crate/newsletter.md) · library · A newsletter list for D1 and SQLite: subscribe with a confirmation email (double opt-in), a guarded SQL contract with send limits, and unsubscribe links for a person and for the one-click POST of a mail client (RFC 8058). · uses 1, used by 1

### Row 4

- [crate `agent-surface`](crate/agent-surface.md) · library · One tool registry, every agent interface: REST dispatch, OpenAPI 3.1, MCP over stateless Streamable HTTP, a UTCP 1.0 manual, an A2A 1.0 agent card and llms.txt, all generated from the same tool definitions. · uses 0, used by 2
- [crate `api-tokens`](crate/api-tokens.md) · library · API keys with a readable prefix: made from 192 random bits, stored only as a SHA-256 digest, read from the request headers, with the D1 and SQLite storage contract. · uses 0, used by 1
- [crate `cli-base`](crate/cli-base.md) · library · What every command line needs: output for people and JSON, errors with a hint, one list of exit codes, the token in the keychain, login, status, doctor, questions, and a description of the program for agents. · uses 0, used by 1
- [crate `mail-delivery`](crate/mail-delivery.md) · library · Prepares one transactional email request for the ZeptoMail HTTP API or a loopback Mailpit, and classifies the response; optional native transport. · uses 1, used by 3
- [crate `passwordless-auth`](crate/passwordless-auth.md) · library · Passwordless sign-in challenges: a six-digit code and a link token, kept only as keyed digests, compared only on a reserved attempt, with the D1 and SQLite storage contract. · uses 0, used by 1
- [crate `rate-limit`](crate/rate-limit.md) · library · Rate limits per caller with a pluggable counter: the client key from an address, levels for outer, anonymous and token callers, one order of checks, and a refusal with Retry-After. · uses 0, used by 1

### Row 5

- [crate `stripe-protocol`](crate/stripe-protocol.md) · library · Runtime-neutral Stripe protocol facts: webhook signature verification, typed events and canonical request encoding. · uses 0, used by 3

### Row 6

- [bot check service `Cloudflare Turnstile`](outside-service/service-cloudflare-turnstile.md) · Bot check service. · uses 0, used by 1
- [email service `ZeptoMail`](outside-service/service-zeptomail.md) · Email service. · uses 0, used by 1
