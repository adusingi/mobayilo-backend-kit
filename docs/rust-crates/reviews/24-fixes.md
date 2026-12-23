---
type: Review
title: "Fixes of review 24 (newsletter)"
description: What was corrected for each finding of review 24 in the newsletter crate and its SQLite example, with the commit and the test that fails without the correction, the local D1 measurements, and what the starter must change.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T15:10:52+09:00" }
---

# Fixes of review 24

The findings are in [review 24](24-newsletter-checkbox.md). The CTO session decided each
correction. Nothing of `newsletter` was released, so the API and the schema changed in
place, without an upgrade note. The starter (`examples/worker-starter`) was not touched;
its changes are listed at the end. A fresh agent reviewed these fixes and the starter
afterwards ([recheck 24](24-newsletter-recheck.md)); its findings and their corrections
are in the second part, "Corrections after the recheck". Each new
guard was turned off once, alone, and a test failed (not a compile error); the file was
then restored with `git checkout`. 26 of 26 guards were killed.

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| M1 — aliases of one inbox bypass the send limit | Column `mailbox` (`Subscription::mailbox`): lowercase, without a `+tag`; `gmail.com` and `googlemail.com` also without dots, as `gmail.com`. `UNIQUE (list, mailbox)` replaces `UNIQUE (list, address)`; the upsert writes `address` with each new token. `forget` deletes by mailbox (index `newsletter_subscribers_mailbox`). An empty local part before the `+` is `InvalidAddress`. README names what stays (other providers' alias rules, catch-all domains). | `7247d58` | newsletter `every_alias_of_one_inbox_has_one_mailbox`, `an_address_without_a_local_part_before_the_tag_is_refused`, `the_care_statements_are_bounded`; newsletter-sqlite `the_aliases_of_one_inbox_get_one_email_and_share_the_day_limit` (the 7 aliases of the review: 1 email), `the_newest_email_decides_the_address_and_the_link`, `a_forget_of_any_alias_deletes_the_inbox_in_every_list` |
| M2 — a stranger writes the name and the consent | `Subscription::new` has no consent. `Consent::new(name, version)` holds the fields of the confirm `POST`; `CONFIRM` writes `name = ?5, consent = ?6`. `consent` is `NULL` until the first confirm. `sql::confirm_page` (one `SELECT` by the token index) decides `Ask { name }`, `AlreadyConfirmed`, `LinkDoesNotWork`. `source` is documented as a constant of the app. `Texts::agreement`: "If you confirm, you agree to get the newsletter of {brand} by email, and you can unsubscribe at any time with the link in each newsletter." | `f85c3bf` | newsletter-sqlite `a_stranger_decides_neither_the_name_nor_the_consent` (the review's probe P2), `an_empty_name_field_is_no_name_and_a_second_post_changes_nothing`, `the_confirm_page_tells_each_case_at_once_and_writes_nothing`; newsletter `the_confirm_page_decision_follows_the_row`, `the_email_says_what_the_person_agrees_to` |
| M3 — the time of the answer tells "not confirmed" | README step 4 and `SUBSCRIBE_ANSWER`: answer first, send after the answer with `ctx.wait_until`; the storage time difference that stays (a write or no write) is named, not measured. | `3ee9bf3` | — (text) |
| M4 — 3 emails a day to an unsubscribed person, and the prune deletes the record | The update of `SUBSCRIBE` never sets the state: an unsubscribed row gets the new token and stays `unsubscribed`. One more term: `state = 'pending' OR sent_at_1 < unsubscribed_at OR sent_at_1 <= now - 604800`. `CONFIRM` accepts `state <> 'confirmed'` and clears `unsubscribed_at`. Table checks: `(state = 'unsubscribed') = (unsubscribed_at IS NOT NULL)`, and a confirmed row has `consent` and `confirmed_at`. Risk 6 corrected (it said about 4 in 30 days; recheck R3: at most 5 in 30 days, 53 in a year, corrected in the second part). | `f85c3bf` | newsletter-sqlite `a_stranger_sends_an_unsubscribed_person_one_email_in_7_days` (the review's probe P3: 5 in 30 days instead of 90; the prune 31 days later deletes 0), `the_week_counts_only_emails_after_the_unsubscribe`, `a_person_who_unsubscribed_can_come_back_at_once`, `an_unsubscribed_person_is_confirmed_again_only_by_a_new_confirmation`; newsletter `the_limits_in_the_sql_are_the_documented_constants` |
| L1 — an old link after a forget says "unsubscribed" | Batch `UNSUBSCRIBE … RETURNING id`, `FIND_UNSUBSCRIBED`; `decide`: `[1, 1]` now, `[0, 1]` before, `[0, 0]` `NoSuchSubscription` ("This link is from an older subscription. Use the link in your newest email."). A row that is unsubscribed with an open token is written: the token is cleared, the first `unsubscribed_at` stays. | `f85c3bf` | newsletter-sqlite `an_old_link_after_a_forget_says_that_the_subscription_is_gone` (probe P4), `an_unsubscribe_clears_the_open_token_of_an_unsubscribed_row`, `the_old_links_of_a_forgotten_person_change_nothing`; newsletter `the_unsubscribe_reader_needs_both_results_in_order` |
| L2 — the reader refuses links that a mail service can change | Names and value are percent-decoded (`+` stays `+`), the value loses ASCII white space at both ends, hexadecimal is read in either case. The id stays canonical decimal, the MAC is compared exactly with `subtle`; a second `t`, also `%74`, is refused. | `fb196ca` | newsletter `an_unsubscribe_link_that_a_mail_service_rewrote_still_works` (each row of the review's table but the `;` separator), `a_confirm_link_is_read_tolerantly`, `a_confirm_link_has_exactly_one_token_of_64_hex_digits` |
| L3 — a refused subscribe writes a row on D1, the ids count requests | README: a table of rows read and written per path on local D1 (below), and risk 8 (the ids show roughly how many subscribes the form got). | `3ee9bf3` | — (text) |
| L4 — a URL that cannot be one header line | `MAX_HEADER_URL_BYTES` = 998 − `"List-Unsubscribe: <>"` = 978; `MAX_PAGE_URL_BYTES` = 978 − 84 = 894, checked as typed and after the encoding of `Url`. `unsubscribe_headers` refuses a user, a password, a fragment, a host-less URL and non-ASCII. | `fb196ca` | newsletter `the_longest_unsubscribe_url_fits_in_one_header_line` (page of 894 B, id 2^53 − 1: the line is exactly 998), `a_page_url_is_measured_after_its_encoding`, `the_headers_refuse_a_user_a_fragment_and_non_ascii` |
| L5 — the quotes leave out what matters | The ZeptoMail quote has the transactional rule; the Gmail quote says "to Gmail accounts" and the one-click sentence. Both pages read again on 2026-12-23; the text is exact. | `3ee9bf3` | — (text) |

## Rows on local D1

wrangler 4.176.2 (as the starter), a throwaway Worker that ran the exact statements and
values of the crate after the fixes, ports 8797 and 9237, stopped at the end. One list,
Ana then Bob.

| Step | Rows | `rows_read` | `rows_written` | `sqlite_sequence` after |
| --- | --- | --- | --- | --- |
| subscribe Ana, new | `[1]` | 3 | 7 | 1 |
| subscribe Ana, refused repeat | `[0]` | 4 | 1 | 2 |
| confirm page `GET`, pending | `[1]` | 1 | 0 | 2 |
| confirm `POST` | `[1, 1]` | 4 | 2 | 2 |
| confirm `POST` again | `[0, 1]` | 3 | 0 | 2 |
| confirm page `GET`, confirmed | `[1]` | 1 | 0 | 2 |
| subscribe Ana, confirmed | `[0]` | 4 | 1 | 3 |
| subscribe Bob, new (id 4) | `[1]` | 3 | 7 | 4 |
| unsubscribe Ana | `[1, 1]` | 4 | 3 | 4 |
| unsubscribe Ana again | `[0, 1]` | 3 | 0 | 4 |
| subscribe Ana, unsubscribed, sent | `[1]` | 4 | 3 | 5 |
| subscribe Ana, unsubscribed, refused | `[0]` | 4 | 1 | 6 |
| unsubscribe Ana, open token cleared | `[1, 1]` | 4 | 3 | 6 |
| count by state | `[2]` | 2 | 0 | 6 |
| forget Bob | `[0]` | 1 | 1 | 6 |
| unsubscribe of id 3 (never stored) | `[0, 0]` | 3 | 0 | 6 |
| prune, nothing to delete | `[0]` | 1 | 0 | 6 |

Plans on local D1 (bound values, no `ANALYZE`): the confirm page and both confirm
statements use the unique token index; both unsubscribe statements
`INTEGER PRIMARY KEY (rowid=?)`; the forget `INDEX newsletter_subscribers_mailbox
(mailbox=?)`; page, count and prune as in the review.

## Decisions and deviations

1. **The 10-minute and 24-hour limits also apply after an unsubscribe.** "Come back at
   once" works when the last email is older than 10 minutes. A person who confirms and
   unsubscribes within 10 minutes of the email waits the rest of the 10 minutes.
2. **An email in the same second as the unsubscribe counts as after it**
   (`sent_at_1 < unsubscribed_at` lets an email through only when it is strictly
   earlier). This is the stricter side.
3. **A repeated unsubscribe that clears an open token is `Unsubscribed`**, not
   `AlreadyUnsubscribed`, because it wrote the row; the page text is the same.
4. **`FIND_UNSUBSCRIBED` checks the state.** After statement 1 a row of the link is
   always unsubscribed, so the check changes no result; it keeps `[1, 0]` as
   `Unavailable` if the two statements ever disagree. It is the one mutation that no
   test can kill (an equivalent mutant), so it is not in the 26.
5. **`+` in a link stays `+`.** The reader percent-decodes but does not read `+` as a
   space, so `t=+42.…` is still refused, as before. The `;` separator of the review's
   table is still refused: the decision did not ask for it.
6. **The email test of "no unsubscribe link"** looked for the word "unsubscribe"; the
   new agreement sentence has it. The test now checks that the only links are the two
   confirm links.
7. **`unsubscribe_headers` also refuses non-ASCII and a URL without a host**, so the
   header is a valid ASCII line.

## Not verified

- The time difference that stays after `ctx.wait_until` (M3): not measured on a Worker.
- Remote D1 numbers and billing; the numbers above are local D1.
- The size of the `cdylib` after the fixes: the README number is from before them.
- Whether a real mail service makes the changes of L2; whether Gmail and Outlook keep
  a header line of 998 characters.

## What the starter must change

- `Subscription::new(list, address, name, source)`: no consent version.
- The confirm `GET`: `sql::confirm_page(&keys, list, &link, policy, now)`, run one
  statement, give the rows `(confirmed, name)` to `decide`; show a name field filled
  with `name` and the consent sentence for `Ask`, or the texts of `AlreadyConfirmed` and
  `LinkDoesNotWork` without a button.
- The confirm `POST`: read the name field, `Consent::new(name, "<version of the page>")`,
  then `sql::confirm(&keys, list, &link, &consent, method, policy, now)`.
- The subscribe: show `SUBSCRIBE_ANSWER`, then send the email in `ctx.wait_until`.
- The unsubscribe `POST`: `sql::unsubscribe(..)` is now a batch: `statements()` in one
  D1 `batch`, then `decide(Ok(&counts))`; the new page text for
  `NoSuchSubscription`; `Unavailable` is `503`; every other decision is `200`.
- `Texts` has a new field `agreement` (only if the starter writes its own `Texts`).
- `MAX_URL_BYTES` is gone (`MAX_PAGE_URL_BYTES`, `MAX_HEADER_URL_BYTES`).
- The migration: the new `SCHEMA` (column `mailbox`, `consent` nullable, two table
  checks, `UNIQUE (list, mailbox)`, index `newsletter_subscribers_mailbox`).

## Corrections after the recheck

The findings are in [recheck 24](24-newsletter-recheck.md); the CTO session decided each
correction. The work is on the branch `fix/newsletter-recheck`. The code went in one
commit (`83c6262`) before its tests (`e0ba84a`, `86c7ea5`): this is a deviation from
test first. To show that each test guards its correction, each guard was turned off
alone, the e2e or the browser test failed (column "Test"), and the file was restored
with `git checkout`. 9 of 9 guards were killed.

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| R1 — only minute limits on the subscribe | The starter runs `forms::sql::record` (form `newsletter`) as one D1 batch after every check of the input and directly before the subscribe, with `DailyLimits::new(20, 40, 200)` (a comment gives the reason of each number). `AlreadySent` 409, `LimitReached` 429, a failed batch 503, each with a true text and the form again with the values and a new stamp. The record never sees the address. `contact_store.rs` became `form_store.rs` (both forms use it). The `newsletter` README asks for a minute limit and a daily limit (step 4, "What the host must do itself"), and has risks 9 and 10; the rows of the record batch are below. | `83c6262`, `ea7dbab` | e2e "the same stamp twice: 409" (the record removed); "the 21st subscribe of one client in a day" (client limit 21); "the form limit (200 in a day)" (form limit 201); "a failed record batch: 503, never sent" (`Unavailable` treated as `Send`) |
| R2 — a send that hangs is cancelled without a log line | `mail::send` has an `AbortSignal` of 10 s (`AbortSignal::timeout`) for the request and the answer body; a stopped send is `Unknown { Timeout }` with the log line "mail: the send was stopped after 10000 ms". The sign-in page now tells `Rejected` ("could not be sent") from `Unknown` ("We could not confirm that the sign-in email was sent ..."); the contact page already did. The Worker adapter in the `mail-delivery` README has the same time limit (CHANGELOG "Unreleased"). | `83c6262` | e2e "stuck mail provider: the send is stopped, with a log line" (a slow provider of 12 s; the send without the signal) |
| R3 — risk 6 said about 4 in 30 days, 52 in a year | "At most 5 in 30 days (days 0, 7, 14, 21 and 28), 53 in a year", also in the first part of this record. | `83c6262` | — (text) |
| R4 — the button keeps the stranger's name by default | **Accepted, no change.** The person sees the name in a field and can change it; risk 7 of the README names it; an empty field would make every honest person type the name again. | — | — |
| R5 — the consent version is the one of the `POST` | The confirm form has a hidden field `consent_version` of `forms`. When it is missing or not `CONSENT_VERSION`, nothing is written: 409, the current sentence, the typed name, a new stamp and the text "The text of this page changed after you opened it ...". The field is only compared; `Consent::new` gets the constant. README step 7 says it. | `83c6262`, `ea7dbab` | e2e "another consent version: nothing is confirmed" (the check removed); "no consent version: nothing is confirmed" (a missing field accepted) |
| R6 — the e2e does not see where the email goes | A new `+tag` address gets the email at exactly that address, the row keeps it in `address` (its `mailbox` is without the tag), and the address without the tag gets nothing. | `e0ba84a` | e2e "a new +tag address: the email goes to exactly that address" (the email sent to `mailbox`) |
| R7 — the heading goes past the edge at 200 % | `h1` wraps (`overflow-wrap: break-word`, `hyphens: auto`); fields are never wider than the page (`max-width: 100%`, found by the new check at 320 px and 200 % on the sign-in page). The layout check runs at 320, 390 and 1440 pixels, at 100 % and 200 % text size, on the newsletter pages, the contact page and the sign-in page. | `83c6262`, `e0ba84a` | browser "confirm page at 320 px, 200 %: nothing overflows" (the wrap of `h1` removed) |

Also: each subscribe of the e2e has its own stamp (a pool of stamps), the exit cleanup
stops the slow mail provider when a check fails (`86c7ea5`), and `stamp` no longer
uses `sed -i` (macOS only).

### Rows of one subscribe on local D1

The record batch of `forms::sql::record` that runs directly before the subscribe
(`RECORD_SEND` and `FIND_STAMP`, bound values, limits 20, 40 and 200; measured on
2026-12-23 with a throwaway Worker under `wrangler dev` 4.176.2):

| Path | Rows returned | `rows_read` | `rows_written` |
| --- | --- | --- | --- |
| record, new stamp, empty table | `[1, 1]` | 5 + 1 | 6 + 0 |
| record, the same stamp again (`AlreadySent`) | `[0, 1]` | 3 + 1 | 0 |
| record, new stamp, 199 sends of the form today | `[1, 1]` | 203 + 1 | 6 + 0 |
| record, new stamp, 200 sends of the form today (`LimitReached`) | `[0, 0]` | 204 + 0 | 0 |

One subscribe of a new inbox is the record and the subscribe: 6 + 3 = 9 rows read and
6 + 7 = 13 rows written on an empty table. The count of the form reads one index entry
for each send of the last 24 hours, so a subscribe reads at most 205 rows more
than the subscribe alone (the limit of the form is 200).
