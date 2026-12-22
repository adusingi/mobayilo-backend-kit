---
type: Review
title: "Fixes of review 20 (0.3.0)"
description: What was corrected for each finding of review 20, with the commit and the test, and what had no second review.
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T22:32:55+09:00" }
---

# Fixes of review 20

The findings are in [review 20](20-network-limit-and-replace.md). All of them are
corrected in version 0.3.0. **No agent reviewed these fixes: the owner decided on a release
without a second review.** The fixes have tests, the CTO session read the changes of the
crates and ran all gates again, and the CI of the release commit is green.

| Finding | Correction | Commit |
| --- | --- | --- |
| H1 — two code counts read the app-wide index | A unary `+` on `with_code` in these two counts. The plan test checks the index of each count, with and without statistics. Local D1, 100 000 rows: 51 607 rows read before, 3 609 after. | `1c4618c` |
| M1 — a failed send limiter looks like a sent email | The starter shows the 503 page and writes one log line without values; e2e test on a database without the migration | `9b81504` |
| M2 — the upgrade text misses a build break | Seven steps in the CHANGELOG, followed on a fresh copy of the 0.2.0 starter | `0cbf829` |
| M3 — a second run of a replace gives no row and no error | The README says "maybe stored"; `Create::find_new` finds the token by its digest | `c0d6377` |
| L1 — the last result of a replace is always empty | `Create::stored_id` reads the results of both modes and refuses a wrong number of results | `c0d6377` |
| L2 — risks 2 and 11 with wrong numbers | Corrected in `crates/passwordless-auth/docs/risks.md` | `0cbf829` |
| L3 — no documented way for "no network" | The host passes the client digest; a test shows that it never binds before the client limit | `9b36fdd` |
| L4 — characters that look blank pass the display rule | They are refused, and the tag characters too; a test keeps the two copies of the rule equal | `4abaf70` |
| L5 — two test runs directly after each other fail | The scripts wait for the end of their processes and refuse a busy port | `00e674f` |
