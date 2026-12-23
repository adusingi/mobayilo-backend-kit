---
type: Ticket
title: "24 — newsletter in the starter, and review of tickets 22 and 23"
description: A newsletter page in the example Worker with every step on D1, an end-to-end test, and an independent review of the checkbox and the newsletter crate.
x-wayfinder-type: task
x-wayfinder-status: claimed
x-wayfinder-blocked-by: ["22", "23"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T12:16:00+09:00" }
---

# 24 — newsletter in the starter, and review of tickets 22 and 23

## Scope

1. The starter: a form with `forms` (name, email, consent box), the confirmation email in Mailpit, the
   confirm page, the unsubscribe page and the one-click `POST`, a migration, the prune in the cron.
2. End-to-end and browser tests of the complete path, also without JavaScript.
3. A review by a fresh agent that did not write the code, then the corrections.
4. The page of the crate on the site, at the release.

## Done when

- [ ] A person can subscribe, confirm and unsubscribe in the starter
- [ ] The review is done and its findings are corrected
- [ ] The owner said yes to the release

## Outcome

The findings of [review 24](../reviews/24-newsletter-checkbox.md) are corrected in the
crate `newsletter` and its example `newsletter-sqlite` on branch `fix/newsletter-review`;
see [the fixes](../reviews/24-fixes.md). The box "The review is done and its findings are
corrected" stays open: the starter must still take the new API and send the confirmation
email after the answer (M3); the list is at the end of the fixes.
