#!/usr/bin/env bash
# The newsletter, part 1 (sourced by e2e.sh after e2e-newsletter-lib.sh): the form,
# the subscribe with one answer for every visitor, and the confirm page with its
# button. Part 2 is in e2e-newsletter-links.sh, the failures in e2e-newsletter-fail.sh.

newsletter_form() {
  r=$(request nw GET /newsletter)
  check "newsletter page opens" 200 "$(status "$r")"
  check "newsletter page Referrer-Policy" strict-origin "$(referrer_policy)"
  check "the consent box comes first, then its label" yes "$(body_has '<input type="checkbox" id="newsletter-consent" name="consent" class="news-control" required value="yes"><label class="news-label" for="newsletter-consent">')"
  check "the box has the sentence of the confirm page" yes "$(body_has "for=\"newsletter-consent\">$CONSENT</label>")"
  check "the consent box is not checked" no "$(body_has ' checked')"
  check "the name is optional" yes "$(body_has 'for="newsletter-name">Your name <span class="news-optional">(optional)</span>')"
  check "newsletter page has no script" no "$(body_has '<script')"
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "consent=")
  check "a missing consent box is refused" 422 "$(status "$r")"
  check "missing box: the problem is shown" yes "$(body_has 'Check this box to continue.')"
  check "missing box: nothing stored" "" "$(state_of ana.news@example.com)"
  r=$(subscribe "$(next_ip)" nw "$(stamp)" $'name=Ana \xe2\x80\xaenews')
  check "a name that an email cannot show is refused" 422 "$(status "$r")"
  check "that name: the page says why" yes "$(body_has 'Your name has a character that an email cannot show.')"
  check "that name: the box stays checked" yes "$(body_has ' value="yes" checked>')"
  check "that name: nothing stored" "" "$(state_of ana.news@example.com)"
  r=$(request nw POST /newsletter -H "Origin: https://attacker.example.com" -H "Sec-Fetch-Site: cross-site" \
    --data-urlencode "form_stamp=$(stamp)" --data-urlencode "email=ana.news@example.com" --data-urlencode "consent=yes")
  check "a cross-site subscribe is refused" 403 "$(status "$r")"
  check "cross-site: nothing stored" "" "$(state_of ana.news@example.com)"
}

newsletter_subscribe() {
  r=$(subscribe "$(next_ip)" nw "$(stamp)")
  NEW_ANSWER=$(answer_of "$r")
  check "subscribe" 200 "$(status "$r")"
  check "subscribe: the one answer" yes "$(body_has "$ANSWER")"
  check "the row is pending, with the typed name" "pending Ana News" "$(db "SELECT state, name FROM newsletter_subscribers WHERE mailbox = 'ana.news@example.com'")"
  check "the email arrives after the answer" yes "$([ -n "$(news_mail ana.news@example.com link)" ] && echo yes || echo no)"
  check "the email names the brand" "Confirm your subscription to Worker Starter" "$(news_mail ana.news@example.com subject)"
  LINK=$(news_mail ana.news@example.com link)
  check "the only links of the email are the confirm link" "$LINK" "$(news_mail ana.news@example.com links)"
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "name=Another Name")
  check "a pending address: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "email=Ana.News+promo@Example.com")
  check "an alias (+tag) of a pending inbox: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  settle
  check "the repeat and the alias: still one email" "1 0" "$(news_mail ana.news@example.com count) $(news_mail ana.news+promo@example.com count)"
  check "one row for the inbox, the name of the first subscribe" "1 Ana News ana.news@example.com" "$(db "SELECT count(*), name, address FROM newsletter_subscribers WHERE mailbox = 'ana.news@example.com'")"
  # A new address gives the same status and body as a pending one.
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "email=bea.news@example.com" "name=Bea")
  check "a new address: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  # The email goes to the typed address, not to the inbox key (`mailbox`).
  r=$(subscribe "$(next_ip)" nw "$(stamp)" "email=Gus+News@Example.com" "name=Gus")
  check "a new +tag address: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  check "a new +tag address: the email goes to exactly that address" yes "$([ -n "$(news_mail gus+news@example.com link)" ] && echo yes || echo no)"
  check "a new +tag address: the row keeps it as the address" "gus+news@example.com" "$(db "SELECT address FROM newsletter_subscribers WHERE mailbox = 'gus@example.com'")"
  settle
  check "a new +tag address: no email to the address without the tag" 0 "$(news_mail gus@example.com count)"
}

newsletter_confirm() {
  local token="${LINK##*t=}"
  r=$(request scanner GET "${LINK#"$ORIGIN"}")
  check "confirm page opens" 200 "$(status "$r")"
  check "confirm page: strict-origin, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "confirm page: the consent sentence" yes "$(body_has "By confirming, you say: $CONSENT")"
  check "confirm page: the name field has the typed name" "Ana News" "$(input_value name)"
  check "confirm page: the name field has a label" yes "$(body_has '<label class="news-label" for="newsletter_confirm-name">Your name')"
  check "confirm page: the button" yes "$(body_has '>Confirm my subscription</button></form>')"
  check "confirm page: close it if you did not ask" yes "$(body_has 'If you did not ask for this, close this page.')"
  check "confirm page: the action has the token and nothing else" "/newsletter/confirm?t=$token" "$(form_action)"
  check "confirm page: the hidden consent version" "$VERSION" "$(field consent_version)"
  check "confirm by GET changes nothing" pending "$(state_of ana.news@example.com)"
  r=$(request scanner GET "/newsletter/confirm?utm_source=mail&t=$token&x=%22%3E")
  check "a link with tracking fields: the action keeps only the token" "/newsletter/confirm?t=$token" "$(form_action)"
  local page_stamp; page_stamp=$(field form_stamp)
  r=$(request evil POST "/newsletter/confirm?t=$token" -H "Origin: https://attacker.example.com" \
    -H "Sec-Fetch-Site: cross-site" --data-urlencode "form_stamp=$page_stamp" --data-urlencode "name=Evil")
  check "a cross-site confirm is refused" 403 "$(status "$r")"
  check "cross-site confirm: a way back to the page" yes "$(body_has "href=\"/newsletter/confirm?t=$token\"")"
  r=$(request evil POST "/newsletter/confirm?t=$token" -H "Origin: null" \
    --data-urlencode "form_stamp=$page_stamp" --data-urlencode "name=Evil")
  check "Origin null is refused" 403 "$(status "$r")"
  check "the refused confirms change nothing" "pending Ana News" "$(db "SELECT state, name FROM newsletter_subscribers WHERE mailbox = 'ana.news@example.com'")"
  request reader GET "${LINK#"$ORIGIN"}" > /dev/null
  r=$(confirm_post reader $'Ana \xe2\x80\xaeChanged')
  check "a bad name on the confirm page is refused" 422 "$(status "$r")"
  check "bad name: the page again, with the reason" yes "$(body_has 'Your subscription is not confirmed yet. Your name has a character that an email cannot show.')"
  check "bad name: the typed value stays" $'Ana \xe2\x80\xaeChanged' "$(input_value name)"
  check "bad name: a new stamp" yes "$([ "$(field form_stamp)" != "$page_stamp" ] && echo yes || echo no)"
  check "bad name: nothing written" pending "$(state_of ana.news@example.com)"
  # A page of another consent sentence (a deploy between the GET and the POST).
  request reader GET "${LINK#"$ORIGIN"}" > /dev/null
  local before; before=$(field form_stamp)
  r=$(confirm_post reader "Ana Typed" "2026-11-v0")
  check "another consent version: nothing is confirmed" 409 "$(status "$r")"
  check "another consent version: the page says that the text changed" yes "$(body_has 'The text of this page changed after you opened it')"
  check "another consent version: the current sentence and version" "yes $VERSION" "$(body_has "By confirming, you say: $CONSENT") $(field consent_version)"
  check "another consent version: the typed name stays" "Ana Typed" "$(input_value name)"
  check "another consent version: a new stamp" yes "$([ "$(field form_stamp)" != "$before" ] && echo yes || echo no)"
  r=$(confirm_post reader "Ana Typed" "-")
  check "no consent version: nothing is confirmed" "409 yes" "$(status "$r") $(body_has 'The text of this page changed after you opened it')"
  check "another or no consent version: nothing written" "pending Ana News" "$(db "SELECT state, name FROM newsletter_subscribers WHERE mailbox = 'ana.news@example.com'")"
  r=$(confirm_post reader "Ana Changed")
  check "confirm by the button at once (stamp of age 0 s or more)" 200 "$(status "$r")"
  check "confirm: the text" yes "$(body_has 'You are on the list.')"
  check "confirm answer: strict-origin, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "the row: confirmed, the changed name, the consent version" "confirmed Ana Changed 2026-12-v1" "$(db "SELECT state, name, consent FROM newsletter_subscribers WHERE mailbox = 'ana.news@example.com'")"
  request reader GET "${LINK#"$ORIGIN"}" > /dev/null
  check "the GET after the confirm: already on the list" yes "$(body_has 'You are already on the list.')"
  check "the GET after the confirm: no form" no "$(body_has '<form')"
  r=$(request reader2 POST "/newsletter/confirm?t=$token" -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" \
    --data-urlencode "form_stamp=$page_stamp" --data-urlencode "name=Second Post" \
    --data-urlencode "consent_version=$VERSION")
  check "the second POST" 200 "$(status "$r")"
  check "the second POST: its own text" yes "$(body_has 'You are already on the list.')"
  check "the second POST changes nothing" "Ana Changed" "$(db "SELECT name FROM newsletter_subscribers WHERE mailbox = 'ana.news@example.com'")"
  local changed="${token%?}$([ "${token: -1}" = 0 ] && echo 1 || echo 0)"
  r=$(request reader GET "/newsletter/confirm?t=$changed")
  check "a changed confirm token" 410 "$(status "$r")"
  check "changed token: its own text, no form" "yes no" "$(body_has 'This link does not work any more. Subscribe again to get a new one.') $(body_has '<form')"
  r=$(request reader GET "/newsletter/confirm?t=abc")
  check "a cut confirm link" 400 "$(status "$r")"
  r=$(subscribe "$(next_ip)" nw "$(stamp)")
  check "a confirmed address: the same status and body" "$NEW_ANSWER" "$(answer_of "$r")"
  settle
  check "a confirmed address: no email" 1 "$(news_mail ana.news@example.com count)"
  CONFIRM_STAMP="$page_stamp"
}

newsletter_flow() {
  newsletter_form
  newsletter_subscribe
  newsletter_confirm
}
