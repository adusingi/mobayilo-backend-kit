---
type: Guide
title: "passwordless-auth: send limits and takeover bounds"
description: The default send limits of passwordless-auth, the bounds they give in any 24-hour window, and the worst-case number of account takeovers for an application of N accounts.
tags: [rust, auth, passwordless, limits]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:18:03+09:00" }
---

# Send limits and takeover bounds

Part of the [passwordless-auth README](../README.md).

`SendLimits::default()`: per address **and** client 3 an hour and 10 a day; per client
10 an hour and 50 a day; 200 a day per network (an IPv6 /48 or one IPv4 address); **R = 3 emails with a code per address and per principal a
day**; **C = 1 000 emails with a code per hour for the whole app**; **50 emails per
address a day**. All windows slide (the last 3 600 or 86 400 seconds); one guarded
`INSERT` applies them all, as step 1 of the issue batch. Past a code ration (or on an
unexpected limiter value) the email carries only the link; only past a mail limit is
the request refused. A storage error refuses (nothing was stored).

The bounds below hold for **any** 24-hour window, whatever the number of clients that
attack. A = 5 attempts per code, L ≤ 1 hour the challenge lifetime, N accounts, and one
guess wins with chance 10⁻⁶. The attempts in a window [w, w + 86 400) come from codes
issued in (w − L, w + 86 400): per address at most 2 · R of them, for the app at most
25 · C (25 hourly groups fit in that span).

| Bound (defaults) | In any 24-hour window | On average per day |
| --- | --- | --- |
| Compared code guesses per address, and per principal | ≤ 2 · R · A = 30 | ≤ R · A = 15 (≤ 5 490 a year: chance ≤ 0.55 %) |
| Compared code guesses for the whole app | ≤ 25 · C · A = 125 000 | ≤ 24 · C · A = 120 000 |
| Emails per address | ≤ 50, of which ≤ 3 with a code | ≤ 50, ≤ 3 with a code |
| Emails per client | ≤ 50 | ≤ 50 |
| Emails per network | ≤ 200 | ≤ 200 |

**Worst-case takeovers for an app of N accounts**, under a constant attack:

- in any 24-hour window: T ≤ A · min(25 · C, 2 · R · N) · 10⁻⁶;
- on average per day: T ≤ A · min(24 · C, R · N) · 10⁻⁶.

Example 1, N = 1 000: on average 5 · min(24 000, 3 000) = 15 000 guesses a day, so
≤ 0.015 takeovers a day (about 5.5 accounts a year, 0.55 % of them); in one window
≤ 0.03. Example 2, N = 1 000 000: 5 · min(24 000, 3 000 000) = 120 000 guesses a
day, so ≤ 0.12 takeovers a day (about 44 accounts a year, 0.004 % of them); in one
window ≤ 0.125. Above N = 8 000 the app ration binds (on average), so the bound stops
growing with N. The test `m1_the_bounds_of_a_sliding_day_hold_as_the_readme_states` checks 2 · R,
25 · C and these numbers. With `CodePolicy::LinkOnly`, T = 0.
