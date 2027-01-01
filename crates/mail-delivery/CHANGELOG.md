---
type: Changelog
title: mail-delivery changelog
description: Notable changes to the mail-delivery crate.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

### Documentation

- In a Cloudflare Worker, the new crate `worker-host` does the connections, so the README points to
  it and not to an adapter to copy. No code change.

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

### Documentation

- The Worker adapter of the README ("Cloudflare Worker") had no time limit: a `fetch`
  of a Worker waits as long as the provider does, and a send in `ctx.wait_until` is then
  cancelled after 30 seconds without a log line. The adapter now gives the request and
  the answer body one `AbortSignal` of 10 seconds, and a stopped send is
  `Unknown(Timeout)`. A failed read of the body is `Unknown` too, not an empty body. No
  change of the crate code.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

All notable changes to `mail-delivery` are recorded here. Versions follow
Semantic Versioning; releases are git tags of this repository.

## 0.3.1 — 2026-12-22

### Fixed

- **A "Send Mail" token with Base64 padding is accepted.** `MailConfig::new` and
  `MailTransport::from_vars` refused a token that ends with `=` or `==` with
  `InvalidInput::Credential`, so a deployment with such a token sent no mail. Now one
  or two `=` at the end are accepted, and the `Authorization` value holds the token
  unchanged. `=` in any other place, three or more `=`, and every other byte that
  0.3.0 refused stay refused. The README section "The token" gives the format.

## 0.3.0 — 2026-12-22

### Added

- `is_display_text`: the rule for display text of the subject and the sender name, as
  a public function (no length limit; an empty text is true).
- `clean_display_text(text, max_bytes)`: removes what the rule refuses, trims white
  space and cuts to at most `max_bytes` at a character boundary. A non-empty result
  with `max_bytes` at most `MAX_SENDER_NAME_BYTES` is a valid sender name and subject.

### Changed (review 20, L4)

- **The rule for display text refuses more.** Also the characters that show as
  nothing (the Hangul fillers U+115F, U+1160, U+3164 and U+FFA0, U+206A to U+206F,
  U+FFF9 to U+FFFB, the Braille blank U+2800) and the tag characters U+E0000 to
  U+E007F. **A change for callers:** a subject or a sender name (also
  `EMAIL_FROM_NAME`) that 0.2.0 accepted with one of them is now refused, also one with the flag of England, Scotland or Wales (U+1F3F4 with tags;
  other flags are pairs of regional indicators and stay). `clean_display_text`
  removes them, so of such a flag only U+1F3F4 (a black flag) stays.

### Upgrade from 0.2.0

The API of 0.2.0 is the same. Check `EMAIL_FROM_NAME` and the subjects for the
characters above: with such an `EMAIL_FROM_NAME`, `MailTransport::from_vars` returns
`InvalidInput::SenderName`.

## 0.2.0 — 2026-12-22

### Added

- `Message::with_reply_to`: an optional reply-to mailbox, sent as `reply_to`
  (ZeptoMail) and `ReplyTo` (Mailpit). It has the mailbox check of the recipient.
- `MailConfig::with_sender_name`, `MailpitConfig::with_sender_name` and the setting
  `EMAIL_FROM_NAME` (`EMAIL_FROM_NAME_VAR`): an optional sender display name, sent as
  `from.name` (ZeptoMail) and `From.Name` (Mailpit). At most 80 bytes
  (`MAX_SENDER_NAME_BYTES`), no space at either end, and the rule for display text
  below.
- One rule for display text, the sender name and the subject (review 19a, L4): no
  control character, U+2028, U+2029, U+200B, U+FEFF, and no bidi embedding, override
  or isolate (U+202A to U+202E, U+2066 to U+2069); review 19c L3 added U+00AD, U+061C,
  U+180E and U+2060 to U+2064. U+200C, U+200D, U+200E and U+200F stay. The rule is a
  list, not a look-alike check.
- `InvalidInput::ReplyTo` and `InvalidInput::SenderName`. A `match` on `InvalidInput`
  without a wildcard arm must add them.
- README sections "Reply-to and sender name", "What the host must do itself" and
  "Risks you accept".

### Changed

- The sender name and the reply-to mailbox count in the message bound. A caller that
  uses neither sends the same JSON as before.
- `MailTransport::from_vars` now reads `EMAIL_FROM_NAME`; before, it ignored it. An
  empty value or one of only white space counts as absent (review 19a, L5). Any other
  invalid value (for example a line break, or more than 80 bytes) is now
  `InvalidInput::SenderName`, so a deployment that already set such a value gets no
  mail transport after the update. Check the value before you update.
- `Message::new` refuses a subject with U+2028, U+2029, U+00AD, U+061C, U+180E,
  U+200B, U+2060 to U+2064, U+FEFF or a bidi embedding, override or isolate (U+202A to
  U+202E, U+2066 to U+2069); before, it refused only control characters (reviews 19a
  L4 and 19c L3).

## 0.1.0 — 2026-12-22

First release. Supported databases: Cloudflare D1 and SQLite.

### Documentation (security review 08, note N5)

- The README no longer derives the `Deployment` from `cfg!(debug_assertions)`.
  It shows a setting that fails closed: only `development` selects
  development, and a missing or unknown value is production.

### Changed (security review 04, finding L4)

- `MailTransport::from_vars` takes a third argument, `Deployment`
  (`Production` or `Development`), that the host's code declares.
- Mailpit needs `MAILPIT_ENABLED=true` beside `MAILPIT_URL`; it is refused in
  production with `InvalidInput::MailpitInProduction`. `MAILPIT_URL` without
  the switch is `InvalidInput::MailpitDisabled`; a switch other than `true` or
  `false` is `InvalidInput::MailpitSwitch`.
- A token variable that is present but empty or blank is
  `InvalidInput::Credential`, not "unset".
- Added `MAILPIT_ENABLED_VAR` and `Deployment`.

### Added

- `MailpitConfig`: a Mailpit transport over HTTP (`POST <base>/api/v1/send`),
  loopback hosts only. Never SMTP.
- `MailTransport` and `MailTransport::from_vars`: the selection rule.
  ZeptoMail when `ZEPTOMAIL_SEND_MAIL_TOKEN` is set, else Mailpit when
  `MAILPIT_URL` is set, else an explicit `NotConfigured`.
- `ZeptoMailEndpoint` and `MailConfig::with_endpoint`: the endpoint is
  configuration, checked by a strict allowlist.
- `PreparedRequest::headers`, `provider` and `classify`: the transport port
  for any HTTP client, such as a Worker `fetch`.
- `classify_mailpit_response`, `Provider`, `REQUEST_TIMEOUT` and the
  setting names `ZEPTOMAIL_TOKEN_VAR`, `EMAIL_FROM_VAR`, `MAILPIT_URL_VAR`.
- `InvalidInput::Endpoint`, `MailpitUrl` and `NotConfigured`.
- Redacting `Debug` for `MailConfig`, `MailpitConfig` and `MailTransport`.
- Requests now also send `Accept: application/json`.

### Changed

- The default endpoint is `https://api.zeptomail.com/v1.1/email`
  (`ZEPTOMAIL_ENDPOINT`). `PROVIDER_ENDPOINT` (`https://cpaas.zoho.com/v1.1/email`)
  is removed.
- `PreparedRequest::endpoint` returns `&str`, and
  `PreparedRequest::authorization` returns `Option<&str>` (`None` for Mailpit).
- `NativeTransport::new` takes any `impl Into<MailTransport>`, so a
  `MailConfig`, a `MailpitConfig` or a selected `MailTransport`.

## Before the first release (imported state)

- Imported from the software-factory crate line: strict ZeptoMail request
  building, accepted / rejected / unknown classification, native HTTPS adapter.
