---
type: Review
title: "Fixes of review 24 (newsletter)"
description: What was corrected for each finding of review 24 in the newsletter crate and its SQLite example, with the commit and the test that fails without the correction, the local D1 measurements, and what the starter must change.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T12:14:00+09:00" }
---

# Fixes of review 24

The findings are in [review 24](24-newsletter-checkbox.md). The CTO session decided each
correction. Nothing of `newsletter` was released, so the API and the schema changed in
place, without an upgrade note. The starter (`examples/worker-starter`) was not touched;
its changes are listed at the end. **No agent reviewed these fixes yet.** Each new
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
