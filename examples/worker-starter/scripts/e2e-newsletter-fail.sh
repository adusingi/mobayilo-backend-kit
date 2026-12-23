#!/usr/bin/env bash
# The newsletter, part 3 (sourced by e2e.sh after e2e-newsletter-links.sh): the minute
# limits, a failed email, a storage failure on each route, the prune of the cron, and
# Workers without a mail provider, without the rate-limit bindings and without the
# table. The slow mail provider is in e2e-newsletter-slow.sh. e2e.sh calls each
# function at its place.

newsletter_limits() {
  stamps_for 30
  fresh_minute
  local n
  for n in $(seq 1 5); do
    subscribe 198.51.100.77 nw "$(stamp)" "email=limit$n@example.com" > /dev/null
  done
  r=$(subscribe 198.51.100.77 nw "$(stamp)" "email=limit6@example.com")
  check "the 6th subscribe of one client in a minute" 429 "$(status "$r")"
  check "client limit: Retry-After" 60 "$(retry_after)"
  check "client limit: never says sent" no "$(says_sent)"
  check "client limit: nothing stored" "" "$(state_of limit6@example.com)"
  fresh_minute
  for n in $(seq 1 20); do
    r=$(subscribe "2001:db8:77:$n::1" nw "$(stamp)" "email=net$n@example.com")
    [ "$(status "$r")" = 200 ] || break
  done
  check "20 subscribes of one network (20 clients)" "20 200" "$n $(status "$r")"
  r=$(subscribe "2001:db8:77:21::1" nw "$(stamp)" "email=net21@example.com")
  check "the 21st subscribe of one network in a minute" 429 "$(status "$r")"
  check "network limit: Retry-After" 60 "$(retry_after)"
  check "network limit: nothing stored" "" "$(state_of net21@example.com)"
}

# The daily limits of forms::sql::record (20 for one client, 200 in all): the record
# runs after the checks of the input and before the subscribe.
newsletter_daily() {
  local twice; twice=$(stamp)
  r=$(subscribe "$(next_ip)" nw "$twice" "email=twice.news@example.com")
  check "a stamp: the first subscribe" 200 "$(status "$r")"
  r=$(subscribe "$(next_ip)" nw "$twice" "email=twice.news@example.com" "name=Twice")
  check "the same stamp twice: 409" 409 "$(status "$r")"
  check "the same stamp twice: the text" yes "$(body_has 'This form was already sent once, so it was not saved again.')"
  check "the same stamp twice: the values again, with a new stamp" "Twice yes" "$(input_value name) $([ "$(field form_stamp)" != "$twice" ] && echo yes || echo no)"
  settle
  check "the same stamp twice: one row, one email" "1 1" "$(db "SELECT count(*) FROM newsletter_subscribers WHERE mailbox = 'twice.news@example.com'") $(news_mail twice.news@example.com count)"

  # 20 sends of one client today: one real, 19 copies of its row in form_sends.
  r=$(subscribe 198.51.100.88 nw "$(stamp)" "email=day1.news@example.com")
  check "the first subscribe of a client today" 200 "$(status "$r")"
  db "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 19) \
INSERT INTO form_sends (form, stamp_digest, client_digest, network_digest, sent_at) \
SELECT f.form, randomblob(32), f.client_digest, f.network_digest, f.sent_at FROM n, \
(SELECT * FROM form_sends WHERE rowid = (SELECT max(rowid) FROM form_sends)) AS f" > /dev/null
  r=$(subscribe 198.51.100.88 nw "$(stamp)" "email=day21.news@example.com")
  check "the 21st subscribe of one client in a day" 429 "$(status "$r")"
  check "client day limit: the text, never sent" "yes no" "$(body_has 'this form has received too many requests in the last 24 hours') $(says_sent)"
  check "client day limit: the values stay" yes "$(body_has 'value="day21.news@example.com"')"
  check "client day limit: nothing stored" "" "$(state_of day21.news@example.com)"

  # The form limit: rows of other clients up to 200 in the last 24 hours.
  local mark; mark=$(db "SELECT max(rowid) FROM form_sends")
  db "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200) \
INSERT INTO form_sends (form, stamp_digest, client_digest, network_digest, sent_at) \
SELECT 'newsletter', randomblob(32), randomblob(32), randomblob(32), CAST(strftime('%s', 'now') AS INTEGER) FROM n \
WHERE i <= 200 - (SELECT count(*) FROM form_sends WHERE form = 'newsletter' AND sent_at > CAST(strftime('%s', 'now') AS INTEGER) - 86400)" > /dev/null
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "email=form200.news@example.com")
  check "the form limit (200 in a day)" 429 "$(status "$r")"
  check "form limit: nothing stored" "" "$(state_of form200.news@example.com)"
  db "DELETE FROM form_sends WHERE rowid > $mark" > /dev/null

  # A failed record batch: nothing stored, no email.
  db "ALTER TABLE form_sends RENAME TO form_sends_away" > /dev/null
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "email=norecord.news@example.com")
  check "a failed record batch: 503, never sent" "503 no" "$(status "$r") $(says_sent)"
  check "a failed record batch: the page says not saved" yes "$(body_has 'We could not save your request. Try again later.')"
  check "a failed record batch: one log line" yes "$(log_has "$WORK/wrangler-vars.log" 'newsletter limit: storage failed')"
  db "ALTER TABLE form_sends_away RENAME TO form_sends" > /dev/null
  check "a failed record batch: nothing stored" "" "$(state_of norecord.news@example.com)"
  settle
  check "a failed record batch: no email" 0 "$(news_mail norecord.news@example.com count)"
}

# The email fails after the answer: the same answer, and a log line without the
# address and without the token.
newsletter_mail_fails() {
  stop_group "${PIDS[0]}"
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "email=down.news@example.com")
  check "the email fails: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  local log="$WORK/wrangler-vars.log"
  check "the email fails: one log line" yes "$(log_has "$log" 'newsletter: confirmation email not sent')"
  check "the email fails: the log has no address" 0 "$(grep -c 'down.news' "$log" || true)"
  check "the email fails: the log has no token" 0 "$(grep -cE '[0-9a-f]{64}' "$log" || true)"
  local rest=("${PIDS[@]:1}")
  PIDS=()
  start_mailpit # Mailpit first again, so stop_worker stops the Worker
  PIDS+=("${rest[@]}")
}

# A storage failure on each route: the table is renamed under the running Worker,
# then renamed back. No page says "sent"; each answer is 503.
newsletter_storage_fails() {
  subscribe "$(next_ip)" nw "$(stamp)" "email=eva.news@example.com" > /dev/null
  local link; link=$(news_mail eva.news@example.com link)
  request st GET "${link#"$ORIGIN"}" > /dev/null
  local action stamp url
  action=$(form_action); stamp=$(field form_stamp)
  url=$(unsubscribe_url "$(id_of ana.news@example.com)")
  db "ALTER TABLE newsletter_subscribers RENAME TO newsletter_away" > /dev/null
  r=$(subscribe "$(next_ip)" st "$(stamp)" "email=fay.news@example.com")
  check "storage fails: subscribe 503, never sent" "503 no" "$(status "$r") $(says_sent)"
  check "storage fails: the subscribe says not saved" yes "$(body_has 'We could not save your request. Try again later.')"
  r=$(request st GET "${link#"$ORIGIN"}")
  check "storage fails: confirm page 503, never sent" "503 no" "$(status "$r") $(says_sent)"
  r=$(request st POST "$action" -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" \
    --data-urlencode "form_stamp=$stamp" --data-urlencode "name=Eva" \
    --data-urlencode "consent_version=$VERSION")
  check "storage fails: confirm POST 503, never sent" "503 no" "$(status "$r") $(says_sent)"
  check "storage fails: the confirm page again, with the name" "Eva" "$(input_value name)"
  r=$(one_click "$url" -F "List-Unsubscribe=One-Click")
  check "storage fails: unsubscribe 503, never sent" "503 no" "$(status "$r") $(says_sent)"
  check "storage fails: the unsubscribe says try again" yes "$(body_has 'We could not unsubscribe you. Try again in a few minutes.')"
  db "ALTER TABLE newsletter_away RENAME TO newsletter_subscribers" > /dev/null
  check "storage fails: the rows are back and unchanged" "pending confirmed" "$(state_of eva.news@example.com) $(state_of ana.news@example.com)"
  for line in 'newsletter: storage failed' 'newsletter confirm page: storage failed' \
    'newsletter confirm: storage failed' 'newsletter unsubscribe: storage failed'; do
    check "storage fails: the log line '$line'" yes "$(log_has "$WORK/wrangler-vars.log" "$line")"
  done
}

# The cron handler (section 6) deletes a pending row after 30 days, and only that.
newsletter_prune_rows() {
  db "INSERT INTO newsletter_subscribers (list, address, mailbox, state, consent, source, token_digest, \
token_at, sent_at_1, created_at, confirmed_at, unsubscribed_at) VALUES \
('news', 'old.pending@example.com', 'old.pending@example.com', 'pending', NULL, 'e2e', randomblob(32), 1000, 1000, 1000, NULL, NULL), \
('news', 'old.confirmed@example.com', 'old.confirmed@example.com', 'confirmed', 'v1', 'e2e', NULL, NULL, 1000, 1000, 1000, NULL), \
('news', 'old.gone@example.com', 'old.gone@example.com', 'unsubscribed', NULL, 'e2e', NULL, NULL, 1000, 1000, NULL, 1000)" > /dev/null
  check "three old rows are there" "pending confirmed unsubscribed" "$(state_of old.pending@example.com) $(state_of old.confirmed@example.com) $(state_of old.gone@example.com)"
}
newsletter_prune() {
  check "the prune deletes an old pending row" "" "$(state_of old.pending@example.com)"
  check "the prune keeps an old confirmed row" confirmed "$(state_of old.confirmed@example.com)"
  check "the prune keeps an old unsubscribed row" unsubscribed "$(state_of old.gone@example.com)"
  check "the prune keeps a new pending row" pending "$(state_of limit1@example.com)"
}

# A Worker without a mail provider stores nothing and says so (section 7).
newsletter_no_mail() {
  request n GET /newsletter > /dev/null
  local stamp; stamp=$(field form_stamp)
  sleep 3
  r=$(subscribe "$(next_ip)" n "$stamp" "email=none.news@example.com")
  check "no mail provider: the subscribe is not saved" 503 "$(status "$r")"
  check "no mail provider: the page says so, never sent" "yes no" "$(body_has 'We could not save your request. Try again later.') $(says_sent)"
  check "no mail provider: nothing stored" "" "$(state_of none.news@example.com)"
}

# A Worker without the rate-limit bindings closes the form, and says so (section 7b).
newsletter_no_limit() {
  request nl GET /newsletter > /dev/null
  local stamp; stamp=$(field form_stamp)
  sleep 3
  r=$(subscribe "$(next_ip)" nl "$stamp" "email=nolimit.news@example.com")
  check "no rate-limit binding: the subscribe is not saved" 503 "$(status "$r")"
  check "no rate-limit binding: the page says so" yes "$(body_has 'We could not save your request. Try again later.')"
  check "no rate-limit binding: nothing stored" "" "$(state_of nolimit.news@example.com)"
  local url; url=$(unsubscribe_url "$(id_of ana.news@example.com)" "$WORK/vars-nolimit")
  r=$(one_click "$url" -F "List-Unsubscribe=One-Click")
  check "no rate-limit binding: a valid unsubscribe still works" "200 unsubscribed" "${r% } $(state_of ana.news@example.com)"
}

# A database with migration 0001 only (no 0003, no 0004): a storage failure (section 8).
newsletter_no_table() {
  request old GET /newsletter > /dev/null
  local stamp; stamp=$(field form_stamp)
  sleep 3
  r=$(subscribe "$(next_ip)" old "$stamp" "email=old.news@example.com")
  check "no newsletter table: 503" 503 "$(status "$r")"
  check "no newsletter table: the page says not saved" yes "$(body_has 'We could not save your request. Try again later.')"
  check "no newsletter table: the page never says sent" no "$(says_sent)"
  check "no newsletter table: the values stay" yes "$(body_has 'value="old.news@example.com"')"
  local log="$WORK/wrangler-vars-0001.log"
  # Migration 0001 only: the record of the daily limits (form_sends) fails first.
  check "no newsletter table: one log line" yes "$(log_has "$log" 'newsletter limit: storage failed')"
  check "no newsletter table: the log has no address" 0 "$(grep -c 'old.news' "$log" || true)"
}
