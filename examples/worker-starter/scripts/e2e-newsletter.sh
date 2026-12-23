#!/usr/bin/env bash
# The newsletter (sourced by e2e.sh after e2e-lib.sh). e2e.sh calls each function
# at its place: newsletter_flow with the Worker running, newsletter_prune in the
# cron section, newsletter_no_mail without a mail provider, newsletter_no_limit without
# the rate-limit bindings, newsletter_no_table on a database without migration 0004.

ANSWER="If this address is not on the list yet, we sent a link to confirm it."

# news_mail TO KIND: "count" of the mails to TO, or of the newest one the confirm
# "link", the "subject", or "no-unsubscribe" (yes when it has no unsubscribe link)
news_mail() {
  python3 -I - "$MAILPIT" "$1" "$2" <<'PY'
import json, re, sys, time, urllib.request
base, to, kind = sys.argv[1:4]
time.sleep(0.3)
found = json.load(urllib.request.urlopen(f"{base}/api/v1/search?query=to:{to}"))
messages = found.get("messages") or []
if kind == "count":
    sys.exit(print(len(messages)))
message = json.load(urllib.request.urlopen(f"{base}/api/v1/message/{messages[0]['ID']}"))
if kind == "subject":
    sys.exit(print(message["Subject"]))
if kind == "no-unsubscribe":
    sys.exit(print("no" if "unsubscribe" in (message["Text"] + message["HTML"]).lower() else "yes"))
match = re.search(r"(https://\S+/newsletter/confirm\?t=[0-9a-f]{64})", message["Text"])
print(match.group(1) if match else "")
PY
}

# db SQL: the values of the rows of one query on the local D1 of the running Worker,
# separated by spaces
db() {
  CI=true npx wrangler d1 execute DB --local --persist-to "${DB_STATE:-$WORK/state}" --json \
    --command "$1" 2> "$WORK/db.log" | python3 -I -c 'import json, sys
rows = json.load(sys.stdin)[0]["results"]
print(" ".join(str(v) for row in rows for v in row.values()))'
}
state_of() { db "SELECT state FROM newsletter_subscribers WHERE address = '$1'"; }
id_of() { db "SELECT id FROM newsletter_subscribers WHERE address = '$1'"; }

# unsubscribe_url ID: the link that an app puts in each newsletter email
# (`keys.unsubscribe_url`), made here from the master key with the derivation of the
# crate (HKDF-SHA256, then HMAC-SHA256 over the list and the id), so the test does not
# need a route that gives it.
unsubscribe_url() {
  python3 -I - "$(sed -n 's/^AUTH_MASTER_KEY=//p' "$WORK/vars")" "$1" "$ORIGIN" <<'PY'
import hashlib, hmac, sys
key, ident, origin = bytes.fromhex(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
prk = hmac.new(b"newsletter.v1", key, hashlib.sha256).digest()
okm = hmac.new(prk, b"newsletter-unsubscribe-link\x01", hashlib.sha256).digest()
data = b"newsletter/unsubscribe/v1\0" + (4).to_bytes(8, "big") + b"news" + ident.to_bytes(8, "big")
print(f"{origin}/newsletter/unsubscribe?t={ident}.{hmac.new(okm, data, hashlib.sha256).hexdigest()}")
PY
}

# subscribe IP JAR STAMP [field=value...]: a same-origin POST of the newsletter form
# from client IP; the default fields are valid (the box is checked), and a later
# field=value of the same name replaces one; "consent=" leaves the box out.
subscribe() {
  local ip="$1" jar="$2" stamp="$3"; shift 3
  local -a fields=("name=Ana News" "email=Ana.News@Example.com" "consent=yes")
  for extra in "$@"; do
    local key="${extra%%=*}" kept=()
    for f in "${fields[@]}"; do [ "${f%%=*}" = "$key" ] || kept+=("$f"); done
    fields=("${kept[@]}")
    [ "$extra" = "consent=" ] || fields+=("$extra")
  done
  local args=(-H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" -H "CF-Connecting-IP: $ip" \
    --data-urlencode "form_stamp=$stamp")
  for field in "${fields[@]}"; do args+=(--data-urlencode "$field"); done
  request "$jar" POST /newsletter "${args[@]}"
}
# button JAR URL: the POST of the button of a link page, as a browser sends it there:
# `Referrer-Policy: no-referrer` makes the Origin `null`; Sec-Fetch-Site stays.
button() {
  request "$1" POST "${2#"$ORIGIN"}" -H "Origin: null" -H "Sec-Fetch-Site: same-origin" --data ""
}
header_of() { tr -d '\r' < "$WORK/headers" | sed -n "s/^$1: //Ip"; }
# link_headers: "<Referrer-Policy> <X-Robots-Tag> <Cache-Control> <meta referrer>" of the answer
link_headers() {
  local meta
  meta=$(sed -n 's/.*<meta name="referrer" content="\([^"]*\)">.*/\1/p' "$WORK/body")
  echo "$(header_of referrer-policy) $(header_of x-robots-tag) $(header_of cache-control) $meta"
}
LINK_HEADERS="no-referrer noindex no-store no-referrer"

newsletter_flow() {
  r=$(request nw GET /newsletter)
  check "newsletter page opens" 200 "$(status "$r")"
  check "newsletter page Referrer-Policy" strict-origin "$(referrer_policy)"
  check "the consent box comes first, then its label" yes "$(body_has '<input type="checkbox" id="newsletter-consent" name="consent" class="news-control" required value="yes"><label class="news-label" for="newsletter-consent">')"
  check "the consent box is not checked" no "$(body_has ' checked')"
  check "the name is optional" yes "$(body_has 'for="newsletter-name">Your name <span class="news-optional">(optional)</span>')"
  check "newsletter page has no script" no "$(body_has '<script')"
  local stamp; stamp=$(field form_stamp)
  sleep 3
  r=$(subscribe "$(next_ip)" nw "$stamp" "consent=")
  check "a missing consent box is refused" 422 "$(status "$r")"
  check "missing box: the problem is shown" yes "$(body_has 'Check this box to continue.')"
  check "missing box: nothing stored" "" "$(state_of ana.news@example.com)"
  check "missing box: no mail" 0 "$(news_mail ana.news@example.com count)"
  r=$(subscribe "$(next_ip)" nw "$stamp" $'name=Ana \xe2\x80\xaenews')
  check "a name that an email cannot show is refused" 422 "$(status "$r")"
  check "that name: the page says why" yes "$(body_has 'Your name has a character that an email cannot show.')"
  check "that name: the box stays checked" yes "$(body_has ' value="yes" checked>')"
  r=$(request nw POST /newsletter -H "Origin: https://attacker.example.com" -H "Sec-Fetch-Site: cross-site" \
    --data-urlencode "form_stamp=$stamp" --data-urlencode "email=ana.news@example.com" --data-urlencode "consent=yes")
  check "a cross-site subscribe is refused" 403 "$(status "$r")"
  r=$(subscribe "$(next_ip)" nw "$stamp")
  check "subscribe" 200 "$(status "$r")"
  check "subscribe: the one answer" yes "$(body_has "$ANSWER")"
  check "subscribe: one confirmation email" 1 "$(news_mail ana.news@example.com count)"
  check "the email names the brand" "Confirm your subscription to Worker Starter" "$(news_mail ana.news@example.com subject)"
  check "the email has no unsubscribe link" yes "$(news_mail ana.news@example.com no-unsubscribe)"
  check "the row is pending" pending "$(state_of ana.news@example.com)"
  r=$(subscribe "$(next_ip)" nw "$stamp" "name=Another Name")
  check "the same subscribe again: the same answer" yes "$(body_has "$ANSWER")"
  check "the same subscribe again: still one email" 1 "$(news_mail ana.news@example.com count)"
  local link; link=$(news_mail ana.news@example.com link)
  check "the email carries the confirm link" yes "$([ -n "$link" ] && echo yes || echo no)"

  # --- confirm ---
  r=$(request scanner GET "${link#"$ORIGIN"}")
  check "confirm page opens" 200 "$(status "$r")"
  check "confirm page: no-referrer, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "confirm page: a button without action" yes "$(body_has '<form method="post"><button type="submit">Confirm my subscription</button></form>')"
  check "confirm by GET changes nothing" pending "$(state_of ana.news@example.com)"
  r=$(request evil POST "${link#"$ORIGIN"}" -H "Origin: https://attacker.example.com" -H "Sec-Fetch-Site: cross-site" --data "")
  check "a cross-site confirm is refused" 403 "$(status "$r")"
  r=$(request evil POST "${link#"$ORIGIN"}" -H "Origin: null" --data "")
  check "Origin null without Sec-Fetch-Site is refused" 403 "$(status "$r")"
  check "the refused confirms change nothing" pending "$(state_of ana.news@example.com)"
  r=$(button reader "$link")
  check "confirm by the button" 200 "$(status "$r")"
  check "confirm: the text" yes "$(body_has 'You are on the list.')"
  check "confirm answer: no-referrer, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "the row is confirmed" confirmed "$(state_of ana.news@example.com)"
  r=$(button reader "$link")
  check "confirm again" 200 "$(status "$r")"
  check "confirm again: its own text" yes "$(body_has 'You are already on the list.')"
  r=$(button reader "${link%?}$([ "${link: -1}" = 0 ] && echo 1 || echo 0)")
  check "a changed confirm token" 410 "$(status "$r")"
  check "changed token: its own text" yes "$(body_has 'This link does not work any more. Subscribe again to get a new one.')"
  r=$(request reader GET "/newsletter/confirm?t=abc")
  check "a cut confirm link" 400 "$(status "$r")"
  r=$(subscribe "$(next_ip)" nw "$stamp")
  check "a confirmed address: the same answer" yes "$(body_has "$ANSWER")"
  check "a confirmed address: no email" 1 "$(news_mail ana.news@example.com count)"

  # --- unsubscribe ---
  local id url; id=$(id_of ana.news@example.com); url=$(unsubscribe_url "$id")
  r=$(request scanner GET "${url#"$ORIGIN"}")
  check "unsubscribe page opens" 200 "$(status "$r")"
  check "unsubscribe page: no-referrer, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "unsubscribe page: a button without action" yes "$(body_has '<form method="post"><button type="submit">Unsubscribe</button></form>')"
  check "unsubscribe by GET changes nothing" confirmed "$(state_of ana.news@example.com)"
  local forged="${url%?}$([ "${url: -1}" = 0 ] && echo 1 || echo 0)"
  r=$(request scanner GET "${forged#"$ORIGIN"}")
  check "a changed signature: the page says so" 400 "$(status "$r")"
  r=$(button reader "$forged")
  check "a changed signature: the POST is refused" 400 "$(status "$r")"
  check "a changed signature changes nothing" confirmed "$(state_of ana.news@example.com)"
  r=$(button reader "$url")
  check "unsubscribe by the button" "200 " "$r"
  check "unsubscribe: the text" yes "$(body_has 'You are unsubscribed.')"
  check "unsubscribe answer: no-referrer, noindex, no-store" "$LINK_HEADERS" "$(link_headers)"
  check "the row is unsubscribed" unsubscribed "$(state_of ana.news@example.com)"
  r=$(button reader "$link")
  check "the old confirm link after an unsubscribe" 410 "$(status "$r")"
  check "the old confirm link changes nothing" unsubscribed "$(state_of ana.news@example.com)"

  # --- one-click (RFC 8058): another origin, no cookie, both body types ---
  local who kind
  for who in bea cara; do
    subscribe "$(next_ip)" nw "$stamp" "email=$who.news@example.com" > /dev/null
    button "$who" "$(news_mail "$who.news@example.com" link)" > /dev/null
    check "$who is confirmed" confirmed "$(state_of "$who.news@example.com")"
  done
  url=$(unsubscribe_url "$(id_of bea.news@example.com)")
  r=$(curl -sk -o "$WORK/body" -D "$WORK/headers" -w '%{http_code} %{redirect_url}' -X POST \
    -H "Origin: https://mail.example.net" -F "List-Unsubscribe=One-Click" "$url")
  check "one-click, multipart, from another origin" "200 " "$r"
  check "one-click multipart: unsubscribed" unsubscribed "$(state_of bea.news@example.com)"
  url=$(unsubscribe_url "$(id_of cara.news@example.com)")
  for kind in first repeat; do
    r=$(curl -sk -o "$WORK/body" -D "$WORK/headers" -w '%{http_code} %{redirect_url}' -X POST \
      -H "Content-Type: application/x-www-form-urlencoded" --data "List-Unsubscribe=One-Click" "$url")
    check "one-click, urlencoded, no origin header ($kind)" "200 " "$r"
  done
  check "one-click urlencoded: unsubscribed" unsubscribed "$(state_of cara.news@example.com)"
  for n in $(seq 1 8); do
    r=$(curl -sk -o /dev/null -w '%{http_code}' -X POST -H "CF-Connecting-IP: 198.51.100.99" \
      -F "List-Unsubscribe=One-Click" "$url")
    [ "$r" = 200 ] || break
  done
  check "no request limit stops a one-click unsubscribe (8 in a row)" "8 200" "$n $r"

  # --- the minute limits of the subscribe ---
  fresh_minute
  for n in $(seq 1 5); do
    subscribe 198.51.100.77 nw "$stamp" "email=limit$n@example.com" > /dev/null
  done
  r=$(subscribe 198.51.100.77 nw "$stamp" "email=limit6@example.com")
  check "the 6th subscribe of one client in a minute" 429 "$(status "$r")"
  check "client limit: Retry-After" 60 "$(retry_after)"
  check "client limit: nothing stored" "" "$(state_of limit6@example.com)"
  fresh_minute
  for n in $(seq 1 20); do
    r=$(subscribe "2001:db8:77:$n::1" nw "$stamp" "email=net$n@example.com")
    [ "$(status "$r")" = 200 ] || break
  done
  check "20 subscribes of one network" "20 200" "$n $(status "$r")"
  r=$(subscribe "2001:db8:77:21::1" nw "$stamp" "email=net21@example.com")
  check "the 21st subscribe of one network in a minute" 429 "$(status "$r")"
  check "network limit: nothing stored" "" "$(state_of net21@example.com)"

  # --- the email fails: the same answer, and a log line without the address ---
  stop_group "${PIDS[0]}"
  r=$(subscribe "$(next_ip)" nw "$stamp" "email=down.news@example.com")
  check "the email fails: the same answer" yes "$(body_has "$ANSWER")"
  sleep 1
  check "the email fails: one log line" 1 "$(grep -c 'newsletter: confirmation email not sent' "$WORK/wrangler-vars.log" || true)"
  check "the email fails: the log has no address" 0 "$(grep -c 'down.news' "$WORK/wrangler-vars.log" || true)"
  local rest=("${PIDS[@]:1}")
  PIDS=()
  start_mailpit # Mailpit first again, so stop_worker stops the Worker
  PIDS+=("${rest[@]}")
}

# The cron handler (section 6) deletes a pending row after 30 days, and only that.
newsletter_prune_rows() {
  db "INSERT INTO newsletter_subscribers (list, address, state, consent, source, token_digest, \
token_at, sent_at_1, created_at) VALUES ('news', 'old.pending@example.com', 'pending', 'v1', 'e2e', \
randomblob(32), 1000, 1000, 1000), ('news', 'old.confirmed@example.com', 'confirmed', 'v1', 'e2e', \
NULL, NULL, 1000, 1000)" > /dev/null
  check "an old pending row is there" pending "$(state_of old.pending@example.com)"
}
newsletter_prune() {
  check "the prune deletes an old pending row" "" "$(state_of old.pending@example.com)"
  check "the prune keeps an old confirmed row" confirmed "$(state_of old.confirmed@example.com)"
  check "the prune keeps a new pending row" pending "$(state_of limit1@example.com)"
}

# A Worker without a mail provider stores nothing and says so (section 7).
newsletter_no_mail() {
  request n GET /newsletter > /dev/null
  local stamp; stamp=$(field form_stamp)
  sleep 3
  r=$(subscribe "$(next_ip)" n "$stamp" "email=none.news@example.com")
  check "no mail provider: the subscribe is not saved" 503 "$(status "$r")"
  check "no mail provider: the page says so" yes "$(body_has 'We could not save your request. Try again later.')"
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
}

# A database without migration 0004: a storage failure (section 8).
newsletter_no_table() {
  request old GET /newsletter > /dev/null
  local stamp; stamp=$(field form_stamp)
  sleep 3
  r=$(subscribe "$(next_ip)" old "$stamp" "email=old.news@example.com")
  check "no newsletter table: 503" 503 "$(status "$r")"
  check "no newsletter table: the page says not saved" yes "$(body_has 'We could not save your request. Try again later.')"
  check "no newsletter table: the page never says sent" no "$(grep -qiw 'sent' "$WORK/body" && echo yes || echo no)"
  check "no newsletter table: the values stay" yes "$(body_has 'value="old.news@example.com"')"
  sleep 1
  check "no newsletter table: one log line" 1 "$(grep -c 'newsletter: storage failed' "$WORK/wrangler-vars-0001.log" || true)"
  check "no newsletter table: the log has no address" 0 "$(grep -c 'old.news' "$WORK/wrangler-vars-0001.log" || true)"
}
