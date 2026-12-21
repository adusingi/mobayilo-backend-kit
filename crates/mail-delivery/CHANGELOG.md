---
type: Changelog
title: mail-delivery changelog
description: Notable changes to the mail-delivery crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:29:27+09:00" }
---

# Changelog

All notable changes to `mail-delivery` are recorded here. Versions follow
Semantic Versioning; releases are git tags of this repository.

## Unreleased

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

## 0.1.0

- Imported from the software-factory crate line: strict ZeptoMail request
  building, accepted / rejected / unknown classification, native HTTPS adapter.
