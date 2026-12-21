---
type: Ticket
title: "14 — Final fixes after the acceptance reviews"
description: Close finding F1 of the final payments review and the small findings of both final reviews, and complete the "Risks you accept" lists.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["12", "13"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T07:25:37+09:00" }
---

# 14 — Final fixes after the acceptance reviews

Part of [the map](../map.md). Sources: [final sign-in review](../reviews/12-auth-final.md), [final payments review](../reviews/13-payments-final.md). Test first. Small, precise changes only: no redesign. The CTO session verifies this ticket itself; no further review round follows.

## Scope — payments

- **F1 (Medium) — a Stripe error answer marks the row `held`.** A non-2xx answer, or a body that is not a subscription object (Stripe error JSON for 429, 5xx, 401), is an `Err` that the host retries; it never becomes `Hold`. The parser takes the HTTP status. The reference refresh handler in `examples/payments-sqlite` follows. Tests: 429, 500, 401 error bodies leave the row unchanged and `access` still answers `RefreshFirst`.
- **F2** `access` asks for a refresh (bounded: at most once per stated interval, from a stored database time) for a row denied on `past_due`, so a lost recovery event is repaired; state the remaining risk.
- **F5** a readable Stripe dispute event always wins over an operator's `resolve_dispute`.
- **F6** `SELECT_REVIEW` lists open disputes.
- **F7** add tests that fail for the four surviving mutations (revision guard of `HOLD_SUBSCRIPTION`, refund rounding, SQL user/customer guard, "other purchase holds the PaymentIntent").
- **Notes** F4: correct the README sentence "the types allow no other order". F7b: correct the "one Stripe call per write" claim. F8: `access` compares the window against a time the docs name precisely (state the clock-difference bound). F9: pin the error codes of the `compile_fail` doctests.
- Add the reviewer's five additions to "Risks you accept".

## Scope — sign-in

- **L2 — `LinkOnly` needs the same `SendLimits` in two calls.** The policy is given once: the value that builds the issue statements is the only source of the code limit, so two different values cannot occur in safe code. Test: the review's reproduction no longer compiles or no longer accepts a code guess.
- **N1** the cookie-header parser accepts only the characters of a real `Cookie` header value; a crafted form body passed as the header binds nothing. Correct the test name that claims too much. **N2** a size limit on the header and the form body (refuse above it). **N4** tests for the four surviving mutations (expiry check of the code reservation, the address ration, exact cookie-name match). **N5** the confirm cookie lives as long as its challenge.
- **L1** correct "Risks you accept": the link-only denial lasts as long as the attack runs; no limit counts all mails of one application (state it, and name the host-side control: a rate limit per client in front of the sign-in route). N3: state the cookie-jar note.

## Done when

- [ ] F1 and L2 each have a test that failed before the fix and passes after it
- [ ] The surviving mutations named in both reviews now fail a test
- [ ] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] "Risks you accept" completed in each README; `## Outcome` written with every contract change
