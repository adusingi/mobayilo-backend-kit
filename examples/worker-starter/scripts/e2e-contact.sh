#!/usr/bin/env bash
# The contact form and its layers (sourced by e2e.sh, with the Worker running).

# --- 5c. the contact form and its layers -----------------------------------------------
r=$(request c GET /contact)
check "contact page opens" 200 "$(status "$r")"
check "contact page has a label for the message" yes "$(body_has '<label class="contact-label" for="contact-message">')"
check "contact page hides the trap" yes "$(body_has '<div class="contact-trap" hidden>')"
check "contact page has no script" no "$(body_has '<script')"
stamps=()
for _ in $(seq 1 18); do request c GET /contact > /dev/null; stamps+=("$(field form_stamp)"); done
r=$(contact c "${stamps[0]}")
check "a send faster than 3 s is not sent yet" 422 "$(status "$r")"
check "too fast: the page says so" yes "$(body_has 'Your message is not sent yet')"
check "too fast: the values stay" yes "$(body_has 'value="Ana Example"')"
check "too fast: nothing in the inbox" 0 "$(inbox count)"
sleep 3
r=$(contact c "${stamps[0]}")
check "contact form is sent" 200 "$(status "$r")"
check "the page says sent" yes "$(body_has 'Your message was sent')"
check "one mail in the inbox" 1 "$(inbox count)"
check "subject names the visitor" "Contact form: Ana Example" "$(inbox subject)"
check "reply-to is the visitor in lowercase" visitor@example.com "$(inbox reply-to)"
r=$(contact c "${stamps[0]}")
check "a second send of one stamp is refused" 409 "$(status "$r")"
check "the page says already sent" yes "$(body_has 'already sent once, so it was not sent again')"
check "still one mail" 1 "$(inbox count)"
r=$(request c POST /contact -H "Origin: https://attacker.example.com" -H "Sec-Fetch-Site: cross-site" \
  --data-urlencode "form_stamp=${stamps[1]}" --data-urlencode "name=Ana Example" \
  --data-urlencode "email=visitor@example.com" --data-urlencode "message=Hello from another site.")
check "cross-site contact POST is refused" 403 "$(status "$r")"
check "cross-site: the page says not sent" yes "$(body_has 'Your message was not sent')"
r=$(contact c "${stamps[2]}" "extra_details=https://spam.example")
check "a filled trap is refused" 400 "$(status "$r")"
check "trap: the page says not sent" yes "$(body_has 'Your message was not sent. Check it, then send it again.')"
check "trap: the values stay" yes "$(body_has 'value="Ana Example"')"
check "trap: the trap comes back empty" no "$(body_has 'spam.example')"
check "trap: the page has a new stamp" no "$([ "$(field form_stamp)" = "${stamps[2]}" ] && echo yes || echo no)"
check "trap: nothing in the inbox" 1 "$(inbox count)"
again=$(field form_stamp)
sleep 3
r=$(contact c "$again")
check "trap: the send from the shown page is sent" 200 "$(status "$r")"
check "trap: one more mail" 2 "$(inbox count)"
r=$(contact c "${stamps[3]}0" "message=A message after a change of the key.")
check "a changed stamp is refused" 400 "$(status "$r")"
check "changed stamp: the values stay" yes "$(body_has 'A message after a change of the key.')"
check "changed stamp: the page says not sent" yes "$(body_has 'Your message was not sent. Check it')"
r=$(contact c "${stamps[4]}" "email=not an address")
check "a wrong address shows the form again" 422 "$(status "$r")"
check "the wrong field has the focus" yes "$(body_has 'aria-describedby="contact-email-hint contact-email-error" aria-invalid="true" autofocus')"
check "the typed address stays" yes "$(body_has 'value="not an address"')"
r=$(contact c "${stamps[5]}" "message=Buy at https://a.example, www.b.example and http://c.example")
check "three links are refused" 422 "$(status "$r")"
check "the error says how many links" yes "$(body_has 'Use at most 2 links')"
r=$(request c POST /contact -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" -H "CF-Connecting-IP: $(next_ip)" \
  --data-urlencode "form_stamp=${stamps[6]}" --data-urlencode "name=Ana Example" --data-urlencode "name=Bob" \
  --data-urlencode "email=visitor@example.com" --data-urlencode "message=Hello from the end-to-end test of the contact form.")
check "a field that comes twice is refused" 400 "$(status "$r")"
check "nothing sent for the refusals" 2 "$(inbox count)"
# One client, 198.51.100.23: 5 posts a minute (the binding), 10 sends a day (D1).
limited() { # $1 = stamp index, $2 = number of the send
  contact_from 198.51.100.23 c "${stamps[$1]}" "name=Limit $2" "email=limit@example.com" \
    "message=Message number $2 of one client."
}
fresh_minute
for n in $(seq 7 11); do
  check "send $((n - 6)) of one client" 200 "$(status "$(limited "$n" $((n - 6)))")"
done
r=$(limited 12 6)
check "the 6th post of one client in a minute is refused" 429 "$(status "$r")"
check "minute limit: the page says not sent and why" yes "$(body_has 'Your message was not sent: too many messages came from your connection in the last minute.')"
check "minute limit: Retry-After" 60 "$(retry_after)"
check "minute limit: nothing sent" 7 "$(inbox count)"
sleep 61
for n in $(seq 12 16); do
  check "send $((n - 6)) of one client" 200 "$(status "$(limited "$n" $((n - 6)))")"
done
sleep 61
r=$(limited 17 11)
check "the 11th send of one client in a day is refused" 429 "$(status "$r")"
check "daily limit: the page says not sent and why" yes "$(body_has 'Your message was not sent: this form has received too many messages in the last 24 hours.')"
check "daily limit: the values stay" yes "$(body_has 'Message number 11 of one client.')"
check "twelve mails in the inbox" 12 "$(inbox count)"
text=$(inbox text)
check "the message comes last, after the separator" yes "$(python3 -I -c 'import sys; t=sys.argv[1]; s="----- The message (the visitor'"'"'s own text) -----\n"; print("yes" if s in t and t.rstrip().endswith("Message number 10 of one client.") and t.index("Name: Limit 10") < t.index(s) else "no")' "$text")"

