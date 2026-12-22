---
type: Changelog
title: passwordless-email changelog
description: Notable changes to the passwordless-email crate, newest first.
tags: [rust, email, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:18:03+09:00" }
---

# Changelog

All notable changes to `passwordless-email` are recorded here. Versions follow
Semantic Versioning; releases are git tags of this repository.

## 0.3.0 — unreleased

No change; the version follows the workspace.

## 0.2.0 — 2026-12-22

### Added

- `render_link_only` and `LinkOnly`: the sign-in email with only the link, for a
  challenge that has no code. Same checks, look and escaping as `render`. The text
  says "This email has only a sign-in link." and never speaks of a code.
- A README with the steps for a Worker with D1, and golden files of the text and HTML
  of both emails (`tests/fixtures/`).

### Changed

- The brand follows one rule for display text (review 19a, L4): no control
  character, U+2028, U+2029, U+00AD, U+061C, U+180E, U+200B, U+2060 to U+2064,
  U+FEFF, and no bidi embedding, override or isolate (U+202A to U+202E, U+2066 to
  U+2069); review 19c L3 added U+00AD, U+061C, U+180E and U+2060 to U+2064. Before,
  only control characters were refused. U+200C, U+200D, U+200E and U+200F stay. Both
  renderers apply it. The rule is a list, not a look-alike check.
- Internal: the checks moved to `check.rs` and the look to `layout.rs`. The output of
  `render` is the same, byte for byte (golden test).

## 0.1.0 — 2026-12-22

First release, as imported from the software-factory crate line, with the workspace
baseline of ticket 07.
