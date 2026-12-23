---
type: Ticket
title: "22 — forms: a checkbox field"
description: One checkbox in a form, for example "I agree to receive updates", checked and written as HTML by the same definition as the other fields.
x-wayfinder-type: task
x-wayfinder-status: claimed
x-wayfinder-blocked-by: ["21"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T10:35:30+09:00" }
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

- [ ] Each point of the scope has a test that fails without it
- [ ] README, CHANGELOG ("Unreleased") and the site page of `forms` no longer say that a checkbox is missing
- [ ] All gates pass
