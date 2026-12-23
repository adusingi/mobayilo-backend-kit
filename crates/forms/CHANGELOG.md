---
type: Changelog
title: forms changelog
description: Changes of the forms crate, newest first.
tags: [rust, forms, spam, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T09:47:00+09:00" }
---

# Changelog

## 0.4.0 — 2026-12-23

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
    10, 30 and 200 in one batch of two statements, read by `Record::decide`; a replay
    and a refusal write no row), `sql::prune` (it always keeps 7 days), and the
    optional Turnstile check (`turnstile::siteverify`, `turnstile::read_siteverify`).
  - `Refusal::Trap` and `Refusal::BadStamp` keep the typed values and their problems.
  - One-line fields lose every control character and U+2028 and U+2029; a text loses
    NUL.
  - `Form::html` shows the problem of a hidden value as an error at the start of the
    form. `Form::max_value_bytes` gives the most bytes of the values.
- `examples/forms-sqlite`: the statements on real SQLite, with requests at the same
  time, the rows that a replay writes (none), the SQLite steps of a known stamp, two
  forms, the 7-day prune, and the query plans.

Review 21 was corrected before the first release (`docs/rust-crates/reviews/21-fixes.md`):
nothing was released with the `replays` column, so the schema changed in place.
