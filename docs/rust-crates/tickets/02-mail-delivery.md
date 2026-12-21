---
type: Ticket
title: "02 — mail-delivery to the stack rule"
description: ZeptoMail default endpoint, Mailpit HTTP transport and a Worker transport for mail-delivery.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["07"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T19:56:00+09:00" }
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

- [ ] Tests for each transport's request, each outcome class and the selection rule
- [ ] Builds for wasm32 with default features
- [ ] README with a short example for a Worker and for a native app
- [ ] All quality gates of the map pass
