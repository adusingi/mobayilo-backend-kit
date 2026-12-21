---
type: Ticket
title: "12 — Sign-in hardening after the third review"
description: Close findings M1, L1–L4 and the notes of the third-round sign-in review, then freeze the contract for the first release.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["10"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T01:32:22+09:00" }
---

# 12 — Sign-in hardening after the third review

Part of [the map](../map.md). Source: [the third-round review](../reviews/10-auth-recheck-2.md). Test first. This is the last fix round before the owner's acceptance: after it, the remaining risks are stated in the README, not fixed.

## Decisions (CTO, for the owner, 2026-12-22 — the owner can change them)

- **Codes are rationed, links are not.** A 6-digit code can be guessed at a rate that scales with the number of accounts; a link cannot. Defaults: at most 3 mails with a code per address per day (15 guesses), then link-only mail. Reason: a real user rarely needs more than 3 codes a day, and link-only mail still signs the user in.
- **An app-wide cap on code mails.** A host setting, default 1,000 mails with a code per hour for the whole application; past it every mail is link-only until the window passes. Reason: it bounds the mass attack of review finding M1 whatever the number of attacking clients.
- **A host can turn codes off** (`CodePolicy::LinkOnly`): then no guessable secret exists at all.

## Scope

- **M1 (Medium) — no limit for the whole application.** Implement the three decisions in the pure policy and in the SQL contract (the app-wide counter is part of the issue batch, fail closed to link-only, never to "send with code"). Recompute and state in the README: guesses per address per day, per principal per day, and the worst-case takeovers per day for an application of N accounts under the app-wide cap, as a formula and two worked examples. State bounds for a sliding 24-hour period, not an average (N2).
- **L1 — "sign out everywhere" leaves open challenges.** It also consumes the principal's open challenges, in the same batch.
- **L2 — `requested_expires_at` in milliseconds is accepted.** Validate it as Unix seconds and cap the session lifetime (host setting with a hard maximum); the challenge lifetime also gets a hard maximum (N3).
- **L3 — a host can read the nonce from the wrong place.** The crate parses the raw `Cookie` header itself and takes the form body field separately; the types make "nonce from the cookie" and "nonce from the form" distinct and non-interchangeable; `open_confirm` cannot be called from the POST path (typestate or separate functions that take the method).
- **L4 and notes.** One confirm cookie per challenge (N5: name includes the challenge id) so two open links do not break each other; README: the confirm button names the address, guidance for mail scanners that submit forms, no link token in logs (guidance for Cloudflare log settings), the clock difference between Worker and database.
- Update README, CHANGELOG and the SQLite example. Then mark the contract as frozen for the first release in the README.

## Done when

- [ ] M1, L1, L2, L3 each have a test that failed before the fix and passes after it
- [ ] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] README has a "Risks you accept" section listing the residual risks of the third review in plain words
- [ ] `## Outcome` written with every contract change and the stated bounds
