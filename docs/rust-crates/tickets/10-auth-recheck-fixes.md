---
type: Ticket
title: "10 — Fix the second-round review findings in sign-in"
description: Close findings A1–A5 and the notes of the second-round sign-in review.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["08"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T21:21:08+09:00" }
---

# 10 — Fix the second-round review findings in sign-in

Part of [the map](../map.md). Source: [the second-round review](../reviews/08-auth-recheck.md). Test first: each finding gets a test that fails before its fix.

## Scope

- **A1 (Medium) — login CSRF through the link confirm step.** The confirm `GET` sets a one-time nonce cookie (`__Host-` prefix, `HttpOnly`, `Secure`, `SameSite=Lax`); the confirm `POST` must carry the matching nonce in the form, checked in constant time, and the host checks `Sec-Fetch-Site`/`Origin`. Put the nonce digest into the `reserve_link` contract so a host cannot skip it: no matching nonce, no reservation. Correct the README claim.
- **A2 (Medium) — cheap lockout.** Past the per-address cap for challenges that carry a code, do not refuse: issue a **link-only** challenge (no code, so nothing to guess), up to a separate, higher per-address mail cap that bounds mail bombing; only past that cap refuse. The guessing bound for codes stays as today; state both bounds, and the bound across several addresses of one principal (N3), in the README.
- **A3 (Low) — late redeem.** The redeem claim uses the time of the redeem batch, not of `evaluate`; a proposal is single-use.
- **A4 (Low) — sign-out.** Add the sign-out statements (retire the session; correct order for the foreign key) and "sign out everywhere" for a principal.
- **A5 (Low) — test gaps.** Add the tests that kill the three SQL-guard mutations named in the review, including "supersede keeps its browser binding".
- **Notes.** N1: the reservation marker is not readable by a plain `SELECT` contract path, or document why forging needs deliberate misuse and add a test. N2: using up the 5 attempts by challenge id — the link path counts attempts separately from the code path, so a stranger with the id cannot kill the owner's code. N4: `__Host-` prefix on the pending cookie and a CSRF guard on the issue form in the documented contract. N5 (mail-delivery README): the deployment comes from an explicit setting, never from `cfg!(debug_assertions)`. README: `now` is in seconds; give the exact conversion for a Worker.
- Update README, CHANGELOG and the SQLite example to the fixed contract.

## Done when

- [ ] A1–A5 each have a test that failed before the fix and passes after it
- [ ] All gates of the map pass (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs)
- [ ] `## Outcome` written with every contract change and the stated bounds
