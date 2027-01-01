---
type: Readme
title: "mobayilo-backend-kit"
description: Open-source Rust building blocks from Mobayilo for sign-in, email, payments and tools for AI agents, for Cloudflare Workers and any Rust server.
tags: [rust, crates, cloudflare-workers, auth, mail, payments, open-source]
---

# mobayilo-backend-kit

Maintained by adusingi. AI tools wrote much of the code.

Open-source Rust building blocks from Mobayilo: sign-in, email, payments and tools for AI agents. The same
code runs on Cloudflare Workers and on any Rust server.

Almost every crate contains logic only. It opens no database connection, sends no HTTP
request and starts no server. Your application does the I/O and passes the data in. This
makes each crate small, easy to test, and usable on more than one platform.

A **connection crate** is the exception: it does the I/O, for one kind of program. It is
separate, and no logic crate depends on it. They are in their own list below.

**Status:** release `v0.7.0` (earlier: `v0.6.0`, `v0.5.0`, `v0.4.0`, `v0.3.1`, `v0.3.0`, `v0.2.0`, `v0.1.0`). Supported databases:
Cloudflare D1 and SQLite. PostgreSQL is not supported.

## Crates

- [`passwordless-auth`](crates/passwordless-auth/README.md) — sign-in by email with a 6-digit code and a link, sessions and sign-out.
- [`passwordless-email`](crates/passwordless-email/README.md) — the text of the sign-in email, with a code or with the link only.
- [`api-tokens`](crates/api-tokens/README.md) — API keys with a readable prefix, stored only as a digest.
- [`mail-delivery`](crates/mail-delivery/README.md) — email through the ZeptoMail HTTP API, and Mailpit in development.
- [`stripe-protocol`](crates/stripe-protocol/README.md) — Stripe webhook signature check and request building.
- [`topup-payments`](crates/topup-payments/README.md) — one-time purchases of credit, with refunds and disputes.
- [`subscription-payments`](crates/subscription-payments/README.md) — subscriptions and the access decision.
- [`rate-limit`](crates/rate-limit/README.md) — rate limits per caller, with the Cloudflare rate-limit binding as the counter.
- [`forms`](crates/forms/README.md) — contact and feedback forms with spam protection that needs no other service.
- [`newsletter`](crates/newsletter/README.md) — a newsletter list: people subscribe, confirm by email, and unsubscribe.
- [`agent-activity`](crates/agent-activity/README.md) — a record of what the agents of a person did, and when, for a page that the owner can read.
- [`agent-surface`](crates/agent-surface/README.md) — one tool registry for REST, OpenAPI, MCP, UTCP, A2A (messages and card) and `llms.txt`.

Connection crates:

- [`cli-base`](crates/cli-base/README.md) — what every command line needs: output for people and JSON, errors with a hint, the token in the keychain, `login`, `status` and `doctor`.
- [`agent-cli`](crates/agent-cli/README.md) — the command line of an `agent-surface` registry: one command for each tool, on top of `cli-base`.
- [`worker-host`](crates/worker-host/README.md) — the connections of a Cloudflare Worker for the crates above: D1, the rate-limit bindings, the requests and callers of `agent-surface`, and mail.

## Use a crate

Add the crate from this repository by tag:

```toml
[dependencies]
passwordless-auth = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "v0.7.0" }
```

Then follow the numbered steps in the README of the crate. [The page of the
examples](examples/README.md) says which one to copy.

## Upgrade from 0.6.0

0.7.0 adds four crates: `worker-host`, `cli-base`, `agent-cli` and `agent-activity`. You need none of
them to update. If you do not use `api-tokens` or `agent-surface`, you change only the tag.

**`api-tokens`: a token now has permissions, and the database needs a migration.**

1. Apply `sql::MIGRATION_0_7` **before** you deploy 0.7.0. The new program does not work on the old
   table.
2. Give the permissions to `sql::create`, and read the columns `permissions` and `name` into
   `FoundRow`. The program does not compile until you do both.
3. Every token from before the migration has no permission. The crate refuses nothing by itself:
   this counts only when your app checks permissions.
4. **Do not run 0.6.0 again after the first token with limited permissions exists.** The old program
   does not know the permissions, so such a token can then do everything.

The [CHANGELOG of the crate](crates/api-tokens/CHANGELOG.md) has each step in full.

**`agent-surface`:**

- **`Interface` has the new variant `Cli`.** A `match` without a wildcard arm does not compile until
  you add it.
- **`/mcp` and `/a2a` answer 401 or 403 to a refused caller also when the body is empty or not
  valid.** Before, this was a parse error.

In a Cloudflare Worker, `worker-host` can take the place of the adapters that you copied from the
READMEs (D1, rate limits, mail). Your copies continue to work.

## Upgrade from 0.5.0

0.6.0 changes only `agent-surface`: other agents can now call your tools with A2A 1.0
messages at `/a2a`. If you do not use this crate, you change only the tag. If you use it:

- **Your router must send `/a2a` to `Registry::handle`**, as it does for `/mcp`. The agent
  card now lists this address.
- **A route of your own at `/a2a` stops working.** Move it, or set another `Paths::a2a`. The
  endpoint cannot be turned off.
- **`Paths` has the new field `a2a`, and `Interface` the new variant `A2a`.** A struct
  literal that names every field, or a `match` without a wildcard arm, does not compile
  until you add them.
- **`allowed_origins` now also opens `/a2a`** for these browser origins.

The [README of the crate](crates/agent-surface/README.md) has the full list in "Update a
host from 0.5.0".

## Upgrade from 0.4.0

0.5.0 adds the crate `newsletter`, a checkbox in `forms` and a limit for a whole network
in `rate-limit`. The crates that you use already need no migration; `newsletter` needs its
schema in a new one. Two changes can break a build:

- **`forms`:** `Kind`, `Problem` and `DefinitionError` have new variants for the checkbox.
- **`rate-limit`:** `Key` has the new variant `Network`.

A `match` on one of these types without a wildcard arm does not compile until you add
the new variants. The adapter for a Worker in the README of `mail-delivery` now stops a
send after 10 seconds. If you copied it, copy the new one: without a time limit, a send that hangs
can end with no log line.

## Upgrade from 0.3.x

0.4.0 adds the crate `forms`. The other crates have no change, so from 0.3.1 you change
only the tag. From 0.3.0 you also get the correction of 0.3.1: a ZeptoMail token that
ends with `=` is accepted.

## Upgrade from 0.2.0

These changes can break a build or a deployment; each crate's `CHANGELOG.md` has the
steps:

- **`passwordless-auth`:** apply the new migration `sql::MIGRATION_0_3` **before** you
  deploy 0.3.0 (a network column for the new daily limit per network), and give
  `network_digest` in `SendSubject` (`NetworkKey` of `rate-limit`). Set
  `Referrer-Policy: strict-origin` on the sign-in pages: `no-referrer` makes browsers
  send `Origin: null`, and the forms are refused.
- **`api-tokens`:** `CreateMode::Replace` is `Replace { newest_seen }`, and `sql::create`
  returns a `Create`: run its `statements()` and read the results with `stored_id`.

- **`mail-delivery` and `passwordless-email`:** the rule for the sender name, the subject
  and the brand refuses more characters: some that look blank, and the tag characters
  (so also the flags of England, Scotland and Wales).

`rate-limit` only adds `NetworkKey`. The other crates have no change.

## Upgrade from 0.1.0

`api-tokens`, `rate-limit` and `agent-surface` are new. `passwordless-auth`,
`stripe-protocol`, `topup-payments` and `subscription-payments` have no code change.
These changes can break a build or a deployment:

- **`mail-delivery`:** `InvalidInput` has two new variants, `ReplyTo` and
  `SenderName`. A `match` on it without a wildcard arm does not compile until you add
  them.
- **`mail-delivery`:** `MailTransport::from_vars` now reads `EMAIL_FROM_NAME`. An empty
  value counts as absent, but an invalid one (a line break, more than 80 bytes, or a
  character that the display rule refuses) gives `InvalidInput::SenderName`, so the
  deployment has no mail transport. Check the value before you deploy.
- **`mail-delivery`:** `Message::new` refuses a subject that 0.1.0 accepted: one with a
  line or paragraph separator, an invisible character (for example U+200B or U+00AD),
  or a bidi control. **`passwordless-email`** refuses a brand name with the same
  characters. See the rule in the README of each crate.
- **`examples/worker-starter`:** the client key of the send limits is now
  `client:<address>`, so the send limit of each client starts again from zero once
  after the update.

Each crate's `CHANGELOG.md` has the full list.

## Databases

- **Cloudflare D1 and SQLite:** supported. The SQL of each crate is written and tested for them.
- **PostgreSQL:** not supported.

## Security

Each crate has a section "Risks you accept" in its README. Read it before you use the
crate. The independent security reviews and the decisions are public in
[`docs/rust-crates/`](docs/rust-crates/index.md). To report a weakness, see
[SECURITY.md](SECURITY.md).

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo audit
cargo deny check
```

## Licence

Apache-2.0. See [LICENSE](LICENSE).
