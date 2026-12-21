---
type: Ticket
title: "08 — Fix the security review findings in sign-in and mail"
description: Close findings H1, M1, L1–L4 and the notes of the auth and mail security review.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["04"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T20:45:42+09:00" }
---

# 08 — Fix the security review findings in sign-in and mail

Part of [the map](../map.md). Source: [the review](../reviews/04-auth-mail.md). Each finding has a reproduction there; first turn each reproduction into a failing test, then fix.

## Scope

- **H1 (High) — parallel guesses pass the attempt limit; a correct code without a cookie is revealed.** Check the browser binding before the code. Reserve an attempt slot atomically before any comparison (one guarded `UPDATE … SET attempts = attempts + 1 WHERE … attempts < limit … RETURNING`); a request that gets no slot is refused without comparing. A success then consumes in the atomic batch as today. Every failure gives one identical refusal (same type, same timing class). Add a test that models D1 (no interactive transaction: each statement or batch is its own unit) with many concurrent guesses: at most 5 comparisons ever happen for one challenge.
- **M1 (Medium) — browser binding is per user, not per challenge.** Store the digest of the asking browser session in the challenge row; the code is valid only from that session. Decide and document the link rule: the link works in another browser only through an explicit confirm step that shows the email address (N2), never silently.
- **L1 — signed-in session lifetime capped by the pending session.** Separate the two lifetimes: a short pending session (the challenge window) and the host's signed-in lifetime.
- **L2 — lockout through the shared daily address limit.** Keep fail-closed, but make one client unable to block an address for a day: document and test the chosen rule (for example the per-client limit is reached first, and the per-address limit counts only distinct clients or has its own shorter window). State the remaining risk in the README.
- **L3 — `prune` never deletes `browser_sessions`.** Prune expired pending and signed-in sessions.
- **L4 — mail selection has no production guard.** Mailpit must be enabled explicitly (a setting such as `MAILPIT_ENABLED=true` together with `MAILPIT_URL`), and a host can declare production so that Mailpit is refused there with an explicit error. A blank token is an error, not "unset".
- **N1, N2.** README: `Referrer-Policy: no-referrer` on the confirm page; the confirm page shows the email address (login CSRF); the send limit is part of the issue step in the SQL contract so a host cannot skip it; constant-time comparison of the CSRF state.
- Update the README integration steps, the CHANGELOGs and the SQLite example to the fixed contract.

## Done when

- [ ] Each of H1, M1, L1, L3, L4 has a test that failed before the fix and passes after it
- [ ] All gates of the map pass on this branch (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] `## Outcome` written, with the rule chosen for L2 and for links in another browser
