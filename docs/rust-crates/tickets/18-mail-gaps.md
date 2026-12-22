---
type: Ticket
title: "18 — Link-only email, reply-to and sender name"
description: Close the known gaps of v0.1.0 in passwordless-email and mail-delivery.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T09:51:50+09:00" }
---

# 18 — Link-only email, reply-to and sender name

Part of [the map](../map.md).

## Scope

- `passwordless-email`: `render_link_only` for a sign-in email without a code. Same checks, same look, same escape rules. The text says that this email has only a link. No text of the link-only email speaks of a code that the user can type.
- `mail-delivery`: an optional reply-to mailbox for a message (a contact form needs it) and an optional sender display name in the configuration (`EMAIL_FROM_NAME`). Both in ZeptoMail and in Mailpit requests. Reply-to has the same mailbox check as the recipient. Display names refuse control characters and line breaks and have a length limit. No change for a caller that uses neither.
- Check the field names against the current ZeptoMail and Mailpit documentation.
- `examples/worker-starter` uses `render_link_only` in place of its own text.

## Done when

- [ ] Tests for both renderers, for the JSON of both providers, and for bad mailboxes and names
- [ ] `scripts/e2e.sh` of the starter passes, with one new check for a link-only email
- [ ] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
