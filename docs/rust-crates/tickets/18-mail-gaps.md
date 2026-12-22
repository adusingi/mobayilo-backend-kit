---
type: Ticket
title: "18 — Link-only email, reply-to and sender name"
description: Close the known gaps of v0.1.0 in passwordless-email and mail-delivery.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T10:06:45+09:00" }
---

# 18 — Link-only email, reply-to and sender name

Part of [the map](../map.md).

## Scope

- `passwordless-email`: `render_link_only` for a sign-in email without a code. Same checks, same look, same escape rules. The text says that this email has only a link. No text of the link-only email speaks of a code that the user can type.
- `mail-delivery`: an optional reply-to mailbox for a message (a contact form needs it) and an optional sender display name in the configuration (`EMAIL_FROM_NAME`). Both in ZeptoMail and in Mailpit requests. Reply-to has the same mailbox check as the recipient. Display names refuse control characters and line breaks and have a length limit. No change for a caller that uses neither.
- Check the field names against the current ZeptoMail and Mailpit documentation.
- `examples/worker-starter` uses `render_link_only` in place of its own text.

## Done when

- [x] Tests for both renderers, for the JSON of both providers, and for bad mailboxes and names
- [x] `scripts/e2e.sh` of the starter passes, with one new check for a link-only email
- [x] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

Worker of 2026-12-22, branch `feat/mail-gaps`. Status `claimed`; the CTO session sets
`resolved`.

### What was built

- `passwordless-email`: `render_link_only(LinkOnly { brand, origin, url, expires_seconds })`.
  It uses the same checks (`src/check.rs`), the same look and escaping (`src/layout.rs`)
  as `render`. The text and HTML say "This email has only a sign-in link."; the lifetime
  sentence is "This link works once, and expires within … of your request." The word
  "code" is in no part of it (test). The output of `render` is the same byte for byte:
  golden files in `tests/fixtures/` were written from the old code before the split.
  Every bad-input case of the old test now runs through both renderers. New README
  and CHANGELOG.
- `mail-delivery`: `Message::with_reply_to` (`reply_to: [{address}]` for ZeptoMail,
  `ReplyTo: [{Email}]` for Mailpit), with the recipient check (`InvalidInput::ReplyTo`).
  `MailConfig::with_sender_name`, `MailpitConfig::with_sender_name` and `EMAIL_FROM_NAME`
  (`from.name`, `From.Name`): 1 to 80 bytes (`MAX_SENDER_NAME_BYTES`), no space at either
  end, no control character, no U+2028 or U+2029 (`InvalidInput::SenderName`). A present
  but blank `EMAIL_FROM_NAME` is an error. Both count in the 16 KiB message bound. The
  existing exact-JSON tests are unchanged and pass: no change for a caller that uses
  neither.
- `examples/worker-starter`: `src/mail.rs` uses `render_link_only` (the link-only email
  now also has HTML). `scripts/e2e.sh` sets `EMAIL_FROM_NAME` and checks it, and checks a
  fourth email to one address: no code, the link, the link-only text and HTML.
- CI wasm32 clippy list has `passwordless-email`; root README links its README;
  `crates/PROVENANCE.md` notes the ticket. The passwordless-auth README step 5 points to
  `render_link_only`. A broken rustdoc link in `stripe-protocol` (there before) is fixed.

### What was measured (local, 2026-12-22)

- Workspace: `cargo fmt --check`, clippy native all features and wasm32 (with
  `passwordless-email`), `cargo test --workspace --all-features --locked` (266 passed),
  `cargo audit`, `cargo deny check`: all pass. `cargo doc --workspace --no-deps`: no warning.
- Starter: fmt, clippy wasm32, `cargo audit` (one allowed advisory, as before), `cargo deny`,
  `npm ci`, `wrangler deploy --dry-run` (upload 711.70 KiB, 254.40 KiB gzip) and
  `scripts/e2e.sh`: **43 of 43 checks passed** (38 before) with Mailpit v1.31.4.
- Worker Wasm: 682 180 B raw, 246 024 B gzip -9 (+3.9 KB, +0.9 KB against ticket 05).
- Field names: checked against the ZeptoMail "Send email" API reference (`from.name`,
  `reply_to[].address`) and the Mailpit send API source (`From.Name`, `ReplyTo[].Email`).
  A request with both, prepared by the crate, sent to a real Mailpit v1.31.4: it stored
  `From: =?utf-8?b?…?= <sender@example.com>` and `Reply-To: <visitor@example.org>`.

### What stays open

- No request was sent to ZeptoMail (no real email): its handling of `from.name` and
  `reply_to` is checked against the documentation only. ZeptoMail documents no length
  limit for a name; 80 bytes is this crate's choice.
- The e2e link-only check needs `wrangler dev` to keep a `CF-Connecting-IP` header from
  the request (it did with wrangler 4.176.2); a deployed Worker gets it from Cloudflare.
- CPU time of `render_link_only` is not measured on its own; CI has not run on GitHub.
