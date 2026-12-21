---
type: Decision
title: "Decisions taken for the owner on 2026-12-22"
description: The design decisions that the CTO session took while the owner was away, with the reason and the effect of each one, confirmed by the owner.
tags: [rust, crates, decisions, auth, payments]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T06:57:12+09:00" }
verified: { by: "human:adusingi", at: "2026-12-22T06:57:12+09:00" }
---

# Decisions taken for the owner on 2026-12-22

The owner gave the CTO session permission to decide during the night of 2026-12-21. The
owner confirmed these decisions on 2026-12-22. Each one is a default in code that a later
ticket can change. The owner decisions D1 to D7 are in [the map](map.md).

## Sign-in (`passwordless-auth`)

### N1 — Codes are rationed, links are not

- **Decision:** one address gets at most 3 emails with a 6-digit code in 24 hours. After that, the email has only the link.
- **Reason:** a code can be guessed and a link cannot. The third review showed that an attacker with many addresses can attack every account at the same time.
- **Effect:** a user who asks for a 4th code in one day gets a link, and can still sign in.
- **Source:** [third review](reviews/10-auth-recheck-2.md) finding M1, [ticket 12](tickets/12-auth-hardening.md).

### N2 — A limit for the whole application

- **Decision:** at most 1,000 emails with a code per hour for one application. The application can set the number. Past the limit, every email is link-only until the hour passes.
- **Reason:** this limits the mass attack for any number of attackers.
- **Effect:** the worst case is about 0.12 broken accounts per day for an application of any size. An attacker can make all emails link-only for one hour.

### N3 — An application can turn codes off

- **Decision:** the setting `CodePolicy::LinkOnly` sends links only.
- **Reason:** then no secret exists that an attacker can guess.

### N4 — Sign-in is not refused when a limit is reached

- **Decision:** when a code limit is reached, the crate sends a link-only email. It refuses only past 50 emails per address per day.
- **Reason:** a refusal lets an attacker lock a user out for a low cost (second review, finding A2).

### N5 — A session has a lifetime, not an end time

- **Decision:** the application gives a duration, at most 400 days. The database adds it to its own clock. A sign-in challenge lives at most 1 hour.
- **Reason:** an end time in milliseconds made a session that never ended (third review, finding L2).
- **Note:** the worker of ticket 12 chose this form. The CTO session reviewed and accepted it at the merge of ticket 12.

## Payments (`topup-payments`, `subscription-payments`)

### N6 — `past_due` keeps access for a grace period only

- **Decision:** a subscription with status `past_due` keeps access for 7 days by default. The application can set 0 to 31 days. Access without a limit is not possible.
- **Reason:** access without a limit loses money. An immediate stop punishes a customer whose card failed once.
- **Source:** [second review](reviews/09-payments-recheck.md) finding R-M3, [ticket 11](tickets/11-payments-recheck-fixes.md).

### N7 — The grace period starts when the database first stores `past_due`

- **Decision:** the start is the database time at the first stored `past_due` state. It stays fixed until Stripe reports a paying state.
- **Reason:** Stripe gives no "failed since" value. The start of the billing period stops a customer too early.
- **Effect:** the start can be later than the real failure by the delivery delay. It is never earlier.
- **Source:** [third review](reviews/11-payments-recheck-2.md) finding P-M2, [ticket 13](tickets/13-payments-hardening.md).

### N8 — D1 and SQLite only; no PostgreSQL in the first release

- **Decision:** the SQL of the Stripe crates supports D1 and SQLite. The READMEs say that PostgreSQL is not supported.
- **Reason:** the second review found that the SQL can lose a refund on PostgreSQL. A correct PostgreSQL version is separate work.
- **Effect:** a project on PostgreSQL cannot use these crates before that work is done.

### N9 — Money records are never deleted while they can change a credit

- **Decision:** the cleanup never deletes a refund or a dispute that is not bound to a purchase.
- **Reason:** a deleted refund gave the full credit back later (third review, finding P-M1).
