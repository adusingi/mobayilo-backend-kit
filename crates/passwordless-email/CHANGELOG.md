---
type: Changelog
title: passwordless-email changelog
description: Notable changes to the passwordless-email crate, newest first.
tags: [rust, email, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

All notable changes to `passwordless-email` are recorded here. Versions follow
Semantic Versioning; releases are git tags of this repository.

## 0.7.0 — 2027-01-01

No change; the version follows the workspace.

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

No change; the version follows the workspace.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

## 0.3.1 — 2026-12-22

No change; the version follows the workspace.

## 0.3.0 — 2026-12-22

### Changed (review 20, L4)

- **The rule for display text refuses more.** Also the characters that show as
  nothing (the Hangul fillers U+115F, U+1160, U+3164 and U+FFA0, U+206A to U+206F,
  U+FFF9 to U+FFFB, the Braille blank U+2800) and the tag characters U+E0000 to
  U+E007F. **A change for callers:** a brand name that 0.2.0 accepted with one of
  them is now refused, also one with the flag of England, Scotland or Wales (U+1F3F4 with tags;
  other flags are pairs of regional indicators and stay). The rule is the one
  of `mail_delivery::is_display_text`; a test of `mail-delivery` keeps the two equal.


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
