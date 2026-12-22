#!/usr/bin/env bash
# End-to-end test of the Worker under `wrangler dev` (local mode, no
# Cloudflare login): code flow, link flow, five wrong codes, sign-out,
# sign-out everywhere, the contact form and each of its layers, and mail
# that is not configured.
#
# Needs: node/npm (`npm install` done), worker-build, curl, python3, openssl
# and Mailpit (https://mailpit.axllent.org). Every file it writes is under
# .wrangler/e2e (git-ignored); your own .dev.vars is never read or changed.
#
# Usage: bash scripts/e2e.sh        (from examples/worker-starter)
# Ports: see scripts/serve.sh (E2E_PORT, E2E_INSPECTOR_PORT, E2E_MAILPIT_PORT,
# E2E_SMTP_PORT).
set -euo pipefail
cd "$(dirname "$0")/.."

WORK=".wrangler/e2e"
source scripts/serve.sh
mkdir -p "$WORK/jars"
TIMES="$WORK/times.tsv"
: > "$TIMES"

PASS=0
check() { # $1 = name, $2 = expected, $3 = actual
  if [ "$2" = "$3" ]; then PASS=$((PASS + 1)); echo "ok   $1"; else echo "FAIL $1: expected '$2', got '$3'"; exit 1; fi
}

# request JAR METHOD PATH [curl args...]: prints "<status> <location>", body in $WORK/body,
# headers in $WORK/headers
request() {
  local jar="$WORK/jars/$1" method="$2" path="$3"; shift 3
  local out
  out=$(curl -sk -X "$method" -b "$jar" -c "$jar" -o "$WORK/body" -D "$WORK/headers" \
    -w '%{http_code} %{redirect_url} %{time_total}' "$@" "$ORIGIN$path")
  printf '%s\t%s\t%s\n' "$method ${path%%\?*}" "${out##* }" "${out%% *}" >> "$TIMES"
  echo "${out% *}"
}
# post JAR PATH field=value...: a same-origin form POST, fields urlencoded
post() {
  local jar="$1" path="$2"; shift 2
  local args=(-H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin")
  for field in "$@"; do args+=(--data-urlencode "$field"); done
  request "$jar" POST "$path" "${args[@]}"
}
status() { echo "${1%% *}"; }
body_has() { grep -qF -- "$1" "$WORK/body" && echo yes || echo no; }
referrer_policy() { tr -d '\r' < "$WORK/headers" | sed -n 's/^referrer-policy: //Ip'; }
field() { python3 -I -c 'import re,sys,html; m=re.search(r"name=\"%s\" value=\"([^\"]*)\"" % sys.argv[1], open(sys.argv[2]).read()); print(html.unescape(m.group(1)) if m else "")' "$1" "$WORK/body"; }

# mail TO KIND: the code ("code"), the link ("link"), the sender name ("from-name"), or
# "link-only" (yes when text and HTML say that the mail has only a link and never name a code)
# of the newest mail to TO
mail() {
  python3 -I - "$MAILPIT" "$1" "$2" <<'PY'
import json, re, sys, time, urllib.request
base, to, kind = sys.argv[1:4]
for _ in range(50):
    found = json.load(urllib.request.urlopen(f"{base}/api/v1/search?query=to:{to}"))
    if found.get("messages"):
        break
    time.sleep(0.2)
else:
    sys.exit("no mail to " + to)
message = json.load(urllib.request.urlopen(f"{base}/api/v1/message/{found['messages'][0]['ID']}"))
text = message["Text"]
if kind == "from-name":
    sys.exit(print(message["From"]["Name"]))
if kind == "link-only":
    only = "This email has only a sign-in link."
    bodies = [text, message["HTML"]]
    sys.exit(print("yes" if all(only in b and "code" not in b.lower() for b in bodies) else "no"))
pattern = r"^(\d{6})$" if kind == "code" else r"(https://\S+/sign-in/link\?id=\S+&token=[0-9a-f]{64})"
match = re.search(pattern, text, re.M)
print(match.group(1) if match else "")
PY
}

# inbox KIND: about the mails to the contact inbox: "count", or of the newest one
# "subject", "reply-to" or "text"
inbox() {
  python3 -I - "$MAILPIT" "$1" <<'PY'
import json, sys, time, urllib.request
base, kind = sys.argv[1:3]
time.sleep(0.3)
found = json.load(urllib.request.urlopen(f"{base}/api/v1/search?query=to:inbox@example.com"))
messages = found.get("messages") or []
if kind == "count":
    sys.exit(print(len(messages)))
message = json.load(urllib.request.urlopen(f"{base}/api/v1/message/{messages[0]['ID']}"))
if kind == "subject":
    print(message["Subject"])
elif kind == "reply-to":
    print(" ".join(a["Address"] for a in message["ReplyTo"]))
else:
    print(message["Text"])
PY
}
# contact JAR STAMP [field=value...]: a same-origin POST of the contact form; the
# default fields are valid, and a later field=value of the same name replaces one.
contact() {
  local jar="$1" stamp="$2"; shift 2
  local -a fields=("name=Ana Example" "email=Visitor@Example.com" \
    "message=Hello from the end-to-end test of the contact form.")
  for extra in "$@"; do
    local key="${extra%%=*}" kept=()
    for f in "${fields[@]}"; do [ "${f%%=*}" = "$key" ] || kept+=("$f"); done
    fields=("${kept[@]}" "$extra")
  done
  post "$jar" /contact "form_stamp=$stamp" "${fields[@]}"
}

# --- start Mailpit and the Worker -------------------------------------------
start_mailpit
write_vars "$WORK/vars" yes
migrate
start_worker "$WORK/vars"
echo "Worker on $ORIGIN, Mailpit on $MAILPIT"

# --- 1. code flow -------------------------------------------------------------
r=$(post a /sign-in email=Reader.Code@Example.com)
check "issue redirects to the code page" "303 $ORIGIN/sign-in/code" "$r"
check "pending cookie is set" yes "$(grep -q '__Host-sign-in-pending' "$WORK/jars/a" && echo yes || echo no)"
code=$(mail reader.code@example.com code)
check "mail carries a 6-digit code" 6 "${#code}"
check "mail names the sender" "Worker Starter" "$(mail reader.code@example.com from-name)"
r=$(post stranger /sign-in/code "code=$code")
check "code from another browser is refused" 400 "$(status "$r")"
r=$(post a /sign-in/code "code=$code")
check "right code signs in" "303 $ORIGIN/account" "$r"
r=$(request a GET /account)
check "protected page opens" 200 "$(status "$r")"
check "protected page names the user" yes "$(body_has reader.code@example.com)"
check "session cookie has the __Host- prefix" yes "$(grep -q '__Host-session' "$WORK/jars/a" && echo yes || echo no)"
r=$(post a /sign-in/code "code=$code")
check "used code is refused" 400 "$(status "$r")"

# --- 2. link flow (opened in another browser) -------------------------------------
post l /sign-in email=reader.link@example.com > /dev/null
link=$(mail reader.link@example.com link)
query="${link#*\?}"
check "mail carries the link" yes "$([ -n "$query" ] && echo yes || echo no)"
r=$(request other GET "/sign-in/link?$query")
check "confirm page opens" 200 "$(status "$r")"
check "confirm button names the address" yes "$(body_has 'Sign in as reader.link@example.com')"
check "GET does not sign in" no "$(grep -q '__Host-session' "$WORK/jars/other" && echo yes || echo no)"
id=$(field id); token=$(field token); principal=$(field principal); nonce=$(field nonce)
r=$(request evil POST /sign-in/link -H "Origin: https://attacker.example.com" -H "Sec-Fetch-Site: cross-site" \
  --data-urlencode "id=$id" --data-urlencode "token=$token" --data-urlencode "principal=$principal" --data-urlencode "nonce=$nonce")
check "cross-site confirm POST is refused" 400 "$(status "$r")"
r=$(post nocookie /sign-in/link "id=$id" "token=$token" "principal=$principal" "nonce=$nonce")
check "confirm POST without the nonce cookie is refused" 400 "$(status "$r")"
r=$(post other /sign-in/link "id=$id" "token=$token" "principal=$principal" "nonce=$nonce")
check "confirm POST signs in" "303 $ORIGIN/account" "$r"
r=$(request other GET /account)
check "link session opens the protected page" yes "$(body_has reader.link@example.com)"
r=$(request again GET "/sign-in/link?$query")
check "used link shows the neutral page" yes "$(body_has 'This link no longer works')"

# --- 3. five wrong codes use up the challenge ---------------------------------------
post w /sign-in email=reader.wrong@example.com > /dev/null
code=$(mail reader.wrong@example.com code)
wrong=$(printf '%06d' $(( (10#$code + 1) % 1000000 )))
for attempt in 1 2 3 4 5; do
  r=$(post w /sign-in/code "code=$wrong")
  check "wrong code $attempt is refused" 400 "$(status "$r")"
done
r=$(post w /sign-in/code "code=$code")
check "right code after five wrong ones is refused" 400 "$(status "$r")"
check "refusal is the neutral message" yes "$(body_has 'This code or link does not work')"

# --- 4. sign-out ------------------------------------------------------------------
request a GET /account > /dev/null
csrf=$(field csrf)
r=$(post a /sign-out "csrf=$(printf '0%.0s' $(seq 1 64))")
check "sign-out with a wrong CSRF value is refused" 403 "$(status "$r")"
r=$(post a /sign-out "csrf=$csrf")
check "sign-out" 200 "$(status "$r")"
r=$(request a GET /account)
check "after sign-out the page redirects" "303 $ORIGIN/" "$r"

# --- 5. sign-out everywhere ---------------------------------------------------------
post e1 /sign-in email=reader.all@example.com > /dev/null
post e1 /sign-in/code "code=$(mail reader.all@example.com code)" > /dev/null
post e2 /sign-in email=reader.all@example.com > /dev/null
post e2 /sign-in/code "code=$(mail reader.all@example.com code)" > /dev/null
check "first device is signed in" 200 "$(status "$(request e1 GET /account)")"
csrf=$(field csrf)
check "second device is signed in" 200 "$(status "$(request e2 GET /account)")"
post e3 /sign-in email=reader.all@example.com > /dev/null
open_code=$(mail reader.all@example.com code)
r=$(post e1 /sign-out/everywhere "csrf=$csrf")
check "sign-out everywhere" 200 "$(status "$r")"
check "second device is signed out" "303 $ORIGIN/" "$(request e2 GET /account)"
r=$(post e3 /sign-in/code "code=$open_code")
check "an open code stops working" 400 "$(status "$r")"

# --- 5b. link-only email ----------------------------------------------------------------
# reader.all had three emails with a code today (section 5): the code ration of the address
# is used up, so the next email has only the link. Another client keeps the limit per
# address and client out of the way.
r=$(request lo POST /sign-in -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" \
  -H "CF-Connecting-IP: 203.0.113.7" --data-urlencode email=reader.all@example.com)
check "fourth email to one address is sent" "303 $ORIGIN/sign-in/code" "$r"
check "fourth email has no code" "" "$(mail reader.all@example.com code)"
check "fourth email carries the link" yes "$([ -n "$(mail reader.all@example.com link)" ] && echo yes || echo no)"
check "fourth email is the link-only email" yes "$(mail reader.all@example.com link-only)"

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
r=$(contact c "${stamps[3]}0")
check "a changed stamp is refused" 400 "$(status "$r")"
r=$(contact c "${stamps[4]}" "email=not an address")
check "a wrong address shows the form again" 422 "$(status "$r")"
check "the wrong field has the focus" yes "$(body_has 'aria-describedby="contact-email-hint contact-email-error" aria-invalid="true" autofocus')"
check "the typed address stays" yes "$(body_has 'value="not an address"')"
r=$(contact c "${stamps[5]}" "message=Buy at https://a.example, www.b.example and http://c.example")
check "three links are refused" 422 "$(status "$r")"
check "the error says how many links" yes "$(body_has 'Use at most 2 links')"
r=$(post c /contact "form_stamp=${stamps[6]}" "name=Ana Example" "name=Bob" "email=visitor@example.com" \
  "message=Hello from the end-to-end test of the contact form.")
check "a field that comes twice is refused" 400 "$(status "$r")"
check "nothing sent for the refusals" 1 "$(inbox count)"
for n in $(seq 7 16); do
  r=$(request c POST /contact -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" -H "CF-Connecting-IP: 198.51.100.23" \
    --data-urlencode "form_stamp=${stamps[$n]}" --data-urlencode "name=Limit $n" \
    --data-urlencode "email=limit@example.com" --data-urlencode "message=Message number $n of one client.")
  check "send $((n - 6)) of one client" 200 "$(status "$r")"
done
r=$(request c POST /contact -H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" -H "CF-Connecting-IP: 198.51.100.23" \
  --data-urlencode "form_stamp=${stamps[17]}" --data-urlencode "name=Limit 11" \
  --data-urlencode "email=limit@example.com" --data-urlencode "message=Message number 11 of one client.")
check "the 11th send of one client in a day is refused" 429 "$(status "$r")"
check "the page says not sent and why" yes "$(body_has 'Your message was not sent: this site has received too many messages')"
check "eleven mails in the inbox" 11 "$(inbox count)"

# --- 6. housekeeping (the cron handler) ----------------------------------------------
check "housekeeping runs" 200 "$(status "$(request cron GET '/__scheduled?cron=17+3+*+*+*')")"
check "housekeeping ran the handler" yes "$(body_has 'Ran scheduled event')"
sleep 1
check "housekeeping batch succeeds" 0 "$(grep -c 'prune:' "$WORK/wrangler-vars.log" || true)"

# --- 7. no mail provider: fail closed -------------------------------------------------
stop_worker
write_vars "$WORK/vars-nomail" no
start_worker "$WORK/vars-nomail"
r=$(post n /sign-in email=reader.none@example.com)
check "no mail provider: sign-in is refused" 503 "$(status "$r")"
check "error page Referrer-Policy" strict-origin "$(referrer_policy)"
r=$(request n GET /missing)
check "not-found page Referrer-Policy" strict-origin "$(referrer_policy)"
check "no mail provider: no pending cookie" no "$(grep -q '__Host-sign-in-pending' "$WORK/jars/n" 2>/dev/null && echo yes || echo no)"

# --- 8. a database without migration 0002: the send limit fails, loudly -------------
# Review 20, M1: a Worker of 0.3.0 on the schema of 0.2.0 (migration forgotten, or the
# Worker deployed first). Every send fails in the limiter; the user gets the 503 page,
# not "check your email", and the log has one line without values.
stop_worker
CI=true npx wrangler d1 execute DB --local --persist-to "$WORK/state-0001" \
  --file migrations/0001_passwordless_auth.sql > "$WORK/migrate-0001.log" 2>&1
write_vars "$WORK/vars-0001" yes
start_worker "$WORK/vars-0001" "$WORK/state-0001"
r=$(post old /sign-in email=reader.old@example.com)
check "schema of 0.2.0: sign-in gives the 503 page" 503 "$(status "$r")"
check "schema of 0.2.0: no pending cookie" no "$(grep -q '__Host-sign-in-pending' "$WORK/jars/old" 2>/dev/null && echo yes || echo no)"
sleep 1
check "schema of 0.2.0: one log line" 1 "$(grep -c 'send limit: storage failed' "$WORK/wrangler-vars-0001.log" || true)"
check "schema of 0.2.0: the log line has no address" 0 "$(grep -c 'reader.old' "$WORK/wrangler-vars-0001.log" || true)"
request old GET /contact > /dev/null
old_stamp=$(field form_stamp)
sleep 3
r=$(contact old "$old_stamp" "email=reader.old@example.com")
check "no contact table: the form is not sent" 503 "$(status "$r")"
check "no contact table: the page says not sent" yes "$(body_has 'Your message was not sent. Try again')"
sleep 1
check "no contact table: one log line" 1 "$(grep -c 'contact limit: storage failed' "$WORK/wrangler-vars-0001.log" || true)"

echo "All $PASS checks passed. Request times: $TIMES"
