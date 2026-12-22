---
type: Readme
title: "mobayilo-backend-kit"
description: Open-source Rust building blocks from Mobayilo for sign-in, email and payments, for Cloudflare Workers and any Rust server.
tags: [rust, crates, cloudflare-workers, auth, mail, payments, open-source]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T10:26:24+09:00" }
---

# mobayilo-backend-kit

Open-source Rust building blocks from Mobayilo: sign-in, email and payments. The same
code runs on Cloudflare Workers and on any Rust server.

Each crate contains logic only. It opens no database connection, sends no HTTP request
and starts no server. Your application does the I/O and passes the data in. This makes
each crate small, easy to test, and usable on more than one platform.

**Status:** first release, tag `v0.1.0`. Supported databases: Cloudflare D1 and SQLite.
PostgreSQL support is the next work.

## Crates

- [`passwordless-auth`](crates/passwordless-auth/README.md) — sign-in by email with a 6-digit code and a link, sessions and sign-out.
- [`passwordless-email`](crates/passwordless-email/README.md) — the text of the sign-in email, with a code or with the link only.
- [`api-tokens`](crates/api-tokens/README.md) — API keys with a readable prefix, stored only as a digest.
- [`mail-delivery`](crates/mail-delivery/README.md) — email through the ZeptoMail HTTP API, and Mailpit in development.
- [`stripe-protocol`](crates/stripe-protocol/README.md) — Stripe webhook signature check and request building.
- [`topup-payments`](crates/topup-payments/README.md) — one-time purchases of credit, with refunds and disputes.
- [`subscription-payments`](crates/subscription-payments/README.md) — subscriptions and the access decision.
- [`rate-limit`](crates/rate-limit/README.md) — rate limits per caller, with the Cloudflare rate-limit binding as the counter.
- [`agent-surface`](crates/agent-surface/README.md) — one tool registry for REST, OpenAPI, MCP, UTCP, the A2A card and `llms.txt`.

## Use a crate

Add the crate from this repository by tag:

```toml
[dependencies]
passwordless-auth = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "v0.1.0" }
```

Then follow the numbered steps in the README of the crate. Working examples are in
[`examples/`](examples/).

## Databases

- **Cloudflare D1 and SQLite:** supported. The SQL of each crate is written and tested for them.
- **PostgreSQL:** not supported yet.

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
