#!/usr/bin/env bash
# The newsletter, part 2 (sourced by e2e.sh after e2e-newsletter.sh): the unsubscribe
# page and its button, the one-click POST of a mail client, an old confirmation link,
# the way back after an unsubscribe, and the link of a deleted row.

# confirm_inbox TO: opens the newest confirm link to TO and presses its button
confirm_inbox() {
  request "c-$1" GET "$(news_mail "$1" link | sed "s|^$ORIGIN||")" > /dev/null
  confirm_post "c-$1" > /dev/null
  check "$1 is confirmed" confirmed "$(state_of "$1")"
}

newsletter_unsubscribe() {
  local url; url=$(unsubscribe_url "$(id_of ana.news@example.com)")
  r=$(request scanner GET "${url#"$ORIGIN"}")
  check "unsubscribe page opens" 200 "$(status "$r")"
  check "unsubscribe page: strict-origin, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "unsubscribe page: a button without action" yes "$(body_has '<form method="post"><button type="submit">Unsubscribe</button></form>')"
  check "unsubscribe by GET changes nothing" confirmed "$(state_of ana.news@example.com)"
  local forged="${url%?}$([ "${url: -1}" = 0 ] && echo 1 || echo 0)"
  r=$(request scanner GET "${forged#"$ORIGIN"}")
  check "a changed signature: the page says so" 400 "$(status "$r")"
  check "a changed signature: no button" no "$(body_has '<form')"
  r=$(request reader POST "${forged#"$ORIGIN"}" -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" --data "")
  check "a changed signature: the POST is refused" 400 "$(status "$r")"
  check "a changed signature changes nothing" confirmed "$(state_of ana.news@example.com)"
  r=$(request reader POST "${url#"$ORIGIN"}" -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" --data "")
  check "unsubscribe by the button: 200, no redirect" "200 " "$r"
  check "unsubscribe: the text" yes "$(body_has 'You are unsubscribed.')"
  check "unsubscribe answer: strict-origin, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "the row is unsubscribed" unsubscribed "$(state_of ana.news@example.com)"
  r=$(request reader GET "${LINK#"$ORIGIN"}")
  check "the old confirm link after an unsubscribe" 410 "$(status "$r")"
  r=$(request reader POST "${LINK#"$ORIGIN"}" -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" \
    --data-urlencode "form_stamp=$CONFIRM_STAMP" --data-urlencode "name=Ana" \
    --data-urlencode "consent_version=$VERSION")
  check "the old confirm link: its POST" 410 "$(status "$r")"
  check "the old confirm link changes nothing" unsubscribed "$(state_of ana.news@example.com)"
}

newsletter_one_click() {
  subscribe "$(next_ip)" nw "$(stamp)" "email=cara.news@example.com" > /dev/null
  confirm_inbox bea.news@example.com
  confirm_inbox cara.news@example.com
  local url; url=$(unsubscribe_url "$(id_of bea.news@example.com)")
  r=$(one_click "$url" -H "Origin: https://mail.example.net" -H "Sec-Fetch-Site: cross-site" \
    -F "List-Unsubscribe=One-Click")
  check "one-click, multipart, from another origin, no cookie" "200 " "$r"
  check "one-click multipart: unsubscribed" unsubscribed "$(state_of bea.news@example.com)"
  url=$(unsubscribe_url "$(id_of cara.news@example.com)")
  for kind in first repeat; do
    r=$(one_click "$url" -H "Content-Type: application/x-www-form-urlencoded" --data "List-Unsubscribe=One-Click")
    check "one-click, urlencoded, no origin header ($kind)" "200 " "$r"
    check "one-click urlencoded ($kind): the text" yes "$(body_has 'You are unsubscribed.')"
  done
  check "one-click urlencoded: unsubscribed" unsubscribed "$(state_of cara.news@example.com)"
  local n
  for n in $(seq 1 8); do
    r=$(one_click "$url" -H "CF-Connecting-IP: 198.51.100.99" -F "List-Unsubscribe=One-Click")
    [ "$r" = "200 " ] || break
  done
  check "no request limit stops a one-click unsubscribe (8 in a row)" "8 200 " "$n $r"
}

# An unsubscribed person stays unsubscribed after a new subscribe, until the confirm.
newsletter_comeback() {
  local before; before=$(news_mail ana.news@example.com count)
  r=$(subscribe "$(next_ip)" nw "$(stamp)")
  check "an unsubscribed address: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  settle
  check "within 10 minutes of the last email: no email" "$before" "$(news_mail ana.news@example.com count)"
  # The last email is older than 10 minutes, and it came before the unsubscribe.
  db "UPDATE newsletter_subscribers SET sent_at_1 = sent_at_1 - 700, token_at = token_at - 700 WHERE mailbox = 'ana.news@example.com'" > /dev/null
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "name=Ana Back")
  check "an unsubscribed address, 10 minutes later: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  local wait_for=$((before + 1)) n
  for _ in $(seq 1 75); do n=$(news_mail ana.news@example.com count); [ "$n" = "$wait_for" ] && break; sleep 0.2; done
  check "an unsubscribed address gets one new email" "$wait_for" "$n"
  check "the row stays unsubscribed until the confirm" unsubscribed "$(state_of ana.news@example.com)"
  local link; link=$(news_mail ana.news@example.com link)
  check "the new email has a new link" yes "$([ "$link" != "$LINK" ] && echo yes || echo no)"
  request back GET "${link#"$ORIGIN"}" > /dev/null
  check "the confirm page asks again, with the new name" "Ana Back" "$(input_value name)"
  check "opening the page changes nothing" unsubscribed "$(state_of ana.news@example.com)"
  r=$(confirm_post back)
  check "the confirm makes the row confirmed again" "200 confirmed" "$(status "$r") $(state_of ana.news@example.com)"
}

# The link of a deleted row (a forget) says what happened and changes nothing.
newsletter_deleted_row() {
  subscribe "$(next_ip)" nw "$(stamp)" "email=dana.news@example.com" > /dev/null
  confirm_inbox dana.news@example.com
  local url; url=$(unsubscribe_url "$(id_of dana.news@example.com)")
  # What sql::forget does: delete every row of the inbox.
  db "DELETE FROM newsletter_subscribers WHERE mailbox = 'dana.news@example.com'" > /dev/null
  r=$(one_click "$url" -F "List-Unsubscribe=One-Click")
  check "the link of a deleted row: 200, no redirect" "200 " "$r"
  check "the link of a deleted row: its own text" yes "$(body_has 'This link is from an older subscription. Use the link in your newest email.')"
  check "the link of a deleted row: no row comes back" "" "$(state_of dana.news@example.com)"
}

newsletter_links() {
  newsletter_unsubscribe
  newsletter_one_click
  newsletter_comeback
  newsletter_deleted_row
}
