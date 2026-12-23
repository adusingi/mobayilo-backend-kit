---
type: Ticket
title: "22 — forms: a checkbox field"
description: One checkbox in a form, for example "I agree to receive updates", checked and written as HTML by the same definition as the other fields.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["21"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T10:50:00+09:00" }
---

# 22 — forms: a checkbox field

Yes of the owner on 2026-12-23. A newsletter form needs a consent box; `forms` has none.

## Scope

1. `Kind::Checkbox` and `Field::checkbox(name, label)`: one box, one yes or no. `.required()` means
   that the box must be checked.
2. **Never checked by default.** The definition has no way to write a checked box on a new page: a
   consent that a person did not give is not a consent. After a refusal, the box keeps what the
   person chose.
3. Reading: absent is "no"; the one value that the crate writes is "yes"; any other value and a box
   that comes twice refuse the form, like the other fields.
4. The checked value has its own method that returns a `bool`, so an app cannot compare texts.
5. HTML: `<input type="checkbox">` first, then its label, the whole label can be clicked; hint and
   problem tied with `aria-describedby`, `aria-invalid`, focus on the first problem. The text of the
   problem says what to do ("Check this box to continue.").
6. Lengths, link limits and `autocomplete` have no meaning for a box: a definition that sets them does
   not compile, or they cannot be set. `max_body_bytes` and `max_value_bytes` count the box.
7. The upgrade note: `Kind` gets a new variant, so a `match` of an app without `_` stops to compile.
   Decide with a reason if `Kind` and `Problem` become `#[non_exhaustive]` now.

## Not in scope

A group of boxes, radio buttons, a change of the starter.

## Done when

- [x] Each point of the scope has a test that fails without it
- [x] README, CHANGELOG ("Unreleased") and the site page of `forms` no longer say that a checkbox is missing
- [x] All gates pass

## Outcome

Branch `feat/forms-checkbox`. No version bump, no tag, no change of the starter.

- `Kind::Checkbox`, `Field::checkbox(name, label)` (`max_chars` 3, no link limit),
  `CHECKBOX_VALUE` (`"yes"`), `Checked::checked(name) -> bool`, `Problem::Unchecked`
  ("Check this box to continue."), `Problem::CheckboxValue`, `DefinitionError::Checkbox`.
- Reading: the body reader now keeps a missing field apart from an empty one, so `box=`
  is refused as "another value" and only a missing box is "no". Other kinds are
  unchanged (missing is still empty for them).
- HTML: `<input type="checkbox" … value="yes">` first, then `<label for>`, then the hint
  and the problem; `checked` only when the typed value is exactly `yes`.
- `Kind`, `Problem` and `DefinitionError` stay exhaustive; the reason and the upgrade note
  are in the CHANGELOG ("Unreleased").
- Tests: `crates/forms/tests/checkbox.rs` (8 tests) and a `compile_fail` doc test on
  `Field::checkbox`. 15 mutations of the new code (required, other value, empty value,
  bool only for a box, `checked` only for `yes`, new page unchecked, box before label,
  each of the four definition guards, body bytes, problem text) are each killed.
- Docs: crate README, CHANGELOG, and the site page of v0.4.0 ("A checkbox field comes with
  the next version."). The root README and `site/catalogue.py` did not mention it.
- Gates: `cargo fmt --check`, workspace clippy (all features), the wasm32 clippy of CI,
  `cargo test --workspace --all-features --locked`, `cargo audit`, `cargo deny check`,
  `python3 site/build.py`, `ikarita check`, and the starter wasm32 clippy: all pass.
- Not done: no browser test of the box (no screen reader, no real click on the label);
  the starter end-to-end and browser scripts were not run, because the starter is
  unchanged.
