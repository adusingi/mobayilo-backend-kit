---
type: Ticket
title: "02 — mail-delivery to the stack rule"
description: ZeptoMail default endpoint, Mailpit HTTP transport and a Worker transport for mail-delivery.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["07"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:31:20+09:00" }
---

# 02 — mail-delivery to the stack rule

Part of [the map](../map.md).

## Scope

- Default endpoint `https://api.zeptomail.com/v1.1/email` (map D2); the endpoint is configuration. Today the crate fixes `https://cpaas.zoho.com/v1.1/email`.
- A Mailpit transport over HTTP (`POST /api/v1/send`), loopback hosts only. Never SMTP.
- A transport port so that a Cloudflare Worker sends with `fetch`; the native adapter stays behind the `native` feature.
- Selection rule from job-search (`crates/shigoto-web/src/mail.rs`): ZeptoMail when a token is set, else Mailpit when enabled, else an explicit "not configured" result. Never a silent default that drops mail.
- Outcome stays: accepted, rejected (provider code only), unknown. No token or body in errors, logs or `Debug`.

## Done when

- [x] Tests for each transport's request, each outcome class and the selection rule
- [x] Builds for wasm32 with default features
- [x] README with a short example for a Worker and for a native app
- [x] All quality gates of the map pass (the mechanical ones; the security review is ticket 04, CPU time and Wasm size are ticket 05)

## Outcome

Done on branch `feat/rust-crates-mail`, local commits after `b792a8c`, the last one this report.
Toolchain: rustc 1.99.1 on aarch64-apple-darwin. No live call to ZeptoMail was made.

### Public API

- `MailTransport::from_vars(var, namespace)`: the selection rule. ZeptoMail when
  `ZEPTOMAIL_SEND_MAIL_TOKEN` is set (it wins), else Mailpit when `MAILPIT_URL` is set,
  else `MailTransport::NotConfigured`, whose `prepare` fails with
  `InvalidInput::NotConfigured`. A present but invalid setting is an error, never a fall-through.
- `MailConfig` (ZeptoMail) with `with_endpoint(ZeptoMailEndpoint)`; default
  `ZEPTOMAIL_ENDPOINT = https://api.zeptomail.com/v1.1/email`. `PROVIDER_ENDPOINT` is removed.
- `MailpitConfig::new(base_url, sender, namespace)`: `POST <base>/api/v1/send`, loopback
  hosts only (`127.0.0.1`, `[::1]`, `localhost`).
- The transport port: `PreparedRequest` (`provider`, `endpoint`, `headers`,
  `authorization`, `body`, `client_reference`, `classify`). No Workers dependency.
- `NativeTransport::new(impl Into<MailTransport>)` behind `native`.

### Gates

| Command | Result |
| --- | --- |
| `cargo fmt --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Pass |
| `cargo clippy -p mail-delivery --lib --target wasm32-unknown-unknown -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 69 tests (45 before; mail-delivery 4 → 28) |
| `cargo test -p mail-delivery --features native` | Pass: 33 tests (5 before) |
| `cargo audit` | Pass |
| `cargo deny check` | Pass |
| `RUSTDOCFLAGS="-D warnings" cargo doc -p mail-delivery --no-deps --all-features` | Pass (extra check) |

No test was removed or weakened. The only edits to existing tests: `PROVIDER_ENDPOINT` →
`ZEPTOMAIL_ENDPOINT`, and the host of the owned TLS test certificate
(`cpaas.zoho.com` → `api.zeptomail.com`). No file is over 300 lines (largest:
`src/native/tests.rs`, 252). No new dependency; the shared workspace files are unchanged.

### Notes for the security review (ticket 04)

- Endpoints use a hand-written allowlist parser (`src/endpoint.rs`), not the `url` crate:
  smaller Wasm and no normalisation surprises. The endpoint is code configuration only,
  not an environment variable.
- The native client is HTTPS only unless the validated endpoint is `http` on a loopback host.
- `Debug` of `MailConfig`, `MailpitConfig` and `MailTransport` shows only the endpoint and
  the namespace. The token is not zeroed in memory.
- `Rejected` keeps the HTTP status only; the ZeptoMail error code (for example `TM_4001`)
  is not parsed. A bounded, allowlisted code could help operators later.
- The Worker example in the README is not compiled in CI; ticket 05 builds it.

