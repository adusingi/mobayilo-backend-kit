---
type: Changelog
title: forms changelog
description: Changes of the forms crate, newest first.
tags: [rust, forms, spam, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T00:48:52+09:00" }
---

# Changelog

## Unreleased

### Added

- The crate: public forms with spam protection, for D1 and SQLite.
  - One `const` definition of the fields (`Form`, `Field`, `Kind`); a wrong
    definition does not compile, and `Form::try_new` gives the `DefinitionError`.
  - `Form::receive`: the body with a size limit, a field that comes twice refuses the
    form, unknown fields are ignored; `Accepted` or a typed `Refusal` with the typed
    values and one `Problem` for each field. An email address passes only when
    `mail-delivery` accepts it as a reply-to.
  - `Form::html` and `Form::hidden_fields`: accessible HTML without script or style.
  - The layers: `check_request` (same origin, a copy of the rule of
    `passwordless-auth` kept equal by a test, and the declared size), the trap field,
    the signed stamp (`FormKeys`, `Stamp`, `StampPolicy`: 3 seconds to 24 hours), the
    link limit (2 by default), `sql::record` (one send per stamp and the daily limits
    10, 30 and 200 in one statement), `sql::prune`, and the optional Turnstile check
    (`turnstile::siteverify`, `turnstile::read_siteverify`).
- `examples/forms-sqlite`: the statements on real SQLite, with requests at the same
  time and the query plans.
