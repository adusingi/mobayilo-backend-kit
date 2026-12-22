---
type: Review
title: "Fixes of review 21 (forms)"
description: What was corrected for each finding of review 21 (forms, forms-sqlite and the contact page of the starter), with the commit and the test that fails without the correction.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T01:43:17+09:00" }
---

# Fixes of review 21

The findings are in [review 21](21-forms.md). The CTO session decided each correction.
Nothing of `forms` was released, so the schema and migration 0003 changed in place (the
column `replays` is gone). **No agent reviewed these fixes yet.** Each corrected guard was
turned off once, and its test failed (last column).

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| M1 — a replay writes, a refused stamp comes back for free | The record is one batch of two statements: `INSERT … SELECT … WHERE NOT EXISTS (this stamp) AND (three counts) ON CONFLICT (stamp_digest) DO NOTHING RETURNING sent_at`, then `SELECT 1 … WHERE stamp_digest = ?`. `Record::decide` reads the rows of each statement in order: `[1, 1]` send, `[0, 1]` already sent, `[0, 0]` limit, anything else or an error unavailable. A replay writes 0 rows. | `9a03852` | forms-sqlite `each_combination_of_a_known_stamp_and_a_reached_limit` (`total_changes` +0 for a replay; with `DO UPDATE` it fails, also `two_sends_of_one_stamp_at_the_same_time_send_once`); forms `the_rows_of_the_batch_decide_and_the_rest_fails_closed` (`[0, _]` or `[1, 0]` accepted: fails) |
| M1 — a known stamp must not run the counts | The stamp is the first term of the `AND`; SQLite stops at it. | `9a03852` | forms-sqlite `a_known_stamp_runs_no_count`: SQLite VM steps through the progress handler of sqlx, 20 000 rows of one client in the window: a new stamp needs more than 60 000 steps, a known stamp less than 500. With the stamp term after the first count: fails. |
| M1 — no minute limit in the starter | `check_client` of `rate-limit` on `POST /contact` after the same-origin check and before the body is read: 5 in 60 seconds, binding `RATE_LIMIT_CONTACT`, `OnFailure::Refuse`. A refusal is 429 with `Retry-After: 60` and "too many messages came from your connection in the last minute". | `5a1bf8e` | e2e "the 6th post of one client in a minute is refused" (without the check: 200); e2e "no rate-limit binding: the form is not sent" (with `Allow`: 200) |
| M1 — the README calls the minute limit an idea | "What the host must do itself": required, with about 205 rows read for one post at the form limit, the Free plan limits (5 million rows read, 100 000 rows written, 100 000 requests a day), 7 200 posts and about 1.5 million rows read a day for one client, about 4 clients for the read limit, and the approximate binding per location. | `e63e2a9` | — (text) |
| M2 — about 20 addresses close the form; the starter blames the network | The starter says "this form has received too many messages in the last 24 hours", true for each limit. Risk 4 of the README: 20 IPv4 addresses or 7 IPv6 /48 networks close the form for everyone for 24 hours; the owner can add another way of contact, a higher form limit or Turnstile. | `5a1bf8e`, `e63e2a9` | e2e "daily limit: the page says not sent and why" |
| M3 — a trap or a stamp refusal drops the message | `Refusal::Trap(Entry)` and `Refusal::BadStamp(Entry)` with the typed values and the problems of the fields. The starter shows them again with a new stamp and an empty trap, "Your message was not sent. Check it, then send it again." | `a3c2a2a`, `5a1bf8e` | forms `a_filled_trap_keeps_the_typed_values_and_their_problems`, `a_bad_stamp_keeps_the_typed_values_and_their_problems`; e2e "trap: the values stay" (with an empty entry: fails), "trap: the send from the shown page is sent", "changed stamp: the values stay"; browser `contactTrapFilledByScript` (trap filled by script, text again, empty trap, new stamp, second send, one mail) |
| M4 — a hidden field is not protected, its problem never shown | Docs of `Kind::Hidden` and `Field::hidden`, and the README: a hidden value is visitor input; use a choice or check it. `Form::html` shows the problem of a hidden value as an error text at the start of the form; the focus goes to the first visible field with a problem. | `91f890a`, `e63e2a9` | forms `the_problem_of_a_hidden_value_is_an_error_at_the_start_of_the_form`, `the_focus_skips_a_hidden_field_that_comes_first` |
| L1 — a longer policy after a prune lets a stamp send again | `sql::prune(now)` takes no policy and always keeps `PRUNE_KEEP_SECONDS` = `MAX_AGE_LIMIT_SECONDS` (7 days). Risk 6 corrected. | `9a03852` | forms `the_prune_keeps_every_row_whose_stamp_can_come_back_under_any_policy` (with 1 day: fails); forms-sqlite `the_prune_keeps_a_stamp_that_a_seven_day_policy_accepts` (the review's case: prune at T+86 411, then a 7-day policy: already sent) |
| L2 — the message text can imitate the name and address lines | One-line fields lose every control character (C0, C1 with U+0085) and U+2028 and U+2029. The starter email: an intro, `Name:`, `Email (reply-to):`, a separator line, then the message last. The README says that visitor text can imitate anything after its start. | `7025ef0`, `5a1bf8e` | forms `one_line_fields_lose_every_control_and_line_separator` (with only CR and LF removed: fails); e2e "the message comes last, after the separator" (with a line after the message: fails) |
| L3 — a field can be longer than a message of `mail-delivery` | `Form::max_value_bytes()` (`const fn`: `max_chars` × 4 for each field). README: a one-line `const` assertion against `mail_delivery::MAX_MESSAGE_BYTES`. The starter counts each part of its message in `src/routes/contact_mail.rs` and asserts it at build time. | `91f890a`, `5a1bf8e` | forms `the_most_value_bytes_count_four_bytes_for_each_character`; the starter build fails with a message of 3 300 characters |
| L4 — two guards that no test kills | A test with a raw `%00` in a text, and a test that a client at its limit on one form can still send on another. | `7025ef0`, `9a03852` | forms `a_text_keeps_its_line_breaks_and_loses_nul` (review mutation 17); forms-sqlite `a_client_at_its_limit_on_one_form_can_send_on_another` (review mutation 24, the form removed from the digest) |
| Password managers | Looked up once: `data-1p-ignore` (1Password, "Compatible website design") and `data-form-type="other"` (Dashlane, its SAWF guide) are in the makers' documentation; `data-lpignore` (LastPass) and `data-bwignore` (Bitwarden) were not found, and the README says "not confirmed". No real password manager was tested; risk 1 says so. | `e63e2a9` | — (text) |
| Catalogue | The line is "Contact forms with spam protection, without another service." | `e63e2a9` | `python3 site/build.py` |

## Decisions and deviations

1. **A counter failure of the minute limit is 503, not 429.** A `rate_limit::Refusal` is
   the same for "over the limit" and for a failed counter (`OnFailure::Refuse`). The
   adapter of the starter (`src/limits.rs`) remembers a failure, so the page can say
   "try again in a few minutes" instead of a false "too many messages". The e2e test
   runs a Worker without the binding.
2. **The plain `NOT EXISTS … AND` form of the CTO session** is kept. A probe on SQLite
   3.55 (20 000 rows) gave 42 VM steps for a known stamp against 60 058 for a new one; a
   `CASE` form gave 45 against 60 066, so it gains nothing. The test above keeps it.
3. **`Record::decide` is a method** of the batch, so the reader of the results comes
   with the statements (as `Create::stored_id` of `api-tokens`). `[1, 0]` (a new row
   that the query does not see) is `Unavailable`.
4. **The e2e test gives each contact post its own client address**, except the limit
   checks, so the minute limit acts only where a check expects it. The limit checks wait
   twice for a new minute (about two minutes more).

## Not verified

- The rows read of the batch on D1: the review measured 204 for the insert on local D1;
  the 1 more row of the stamp query is from the query plan, not measured on D1.
- The minute limit on a deployed Worker (only `wrangler dev`, whose binding counts
  locally); the binding is approximate and per location in production.
- The ignore attributes of LastPass and Bitwarden; any real password manager.
