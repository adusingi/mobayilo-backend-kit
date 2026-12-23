#!/usr/bin/env bash
# End-to-end test of the Worker under `wrangler dev` (local mode, no
# Cloudflare login): code flow, link flow, five wrong codes, sign-out,
# sign-out everywhere, the contact form and each of its layers, the
# newsletter (scripts/e2e-newsletter*.sh, with a slow mail provider in
# scripts/slow-mail.py), and mail that is not configured. The helpers are in
# scripts/e2e-lib.sh and scripts/e2e-newsletter-lib.sh.
#
# Needs: node/npm (`npm install` done), worker-build, curl, python3, openssl
# and Mailpit (https://mailpit.axllent.org). Every file it writes is under
# .wrangler/e2e (git-ignored); your own .dev.vars is never read or changed.
#
# Usage: bash scripts/e2e.sh        (from examples/worker-starter)
# Ports: see scripts/serve.sh (E2E_PORT, E2E_INSPECTOR_PORT, E2E_MAILPIT_PORT,
# E2E_SMTP_PORT, E2E_SLOW_MAIL_PORT).
set -euo pipefail
cd "$(dirname "$0")/.."

WORK=".wrangler/e2e"
source scripts/serve.sh
mkdir -p "$WORK/jars"
TIMES="$WORK/times.tsv"
: > "$TIMES"
source scripts/e2e-lib.sh
source scripts/e2e-newsletter-lib.sh
source scripts/e2e-newsletter.sh
source scripts/e2e-newsletter-links.sh
source scripts/e2e-newsletter-fail.sh
source scripts/e2e-newsletter-slow.sh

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

source scripts/e2e-contact.sh

# --- 5d. the newsletter: subscribe, confirm, unsubscribe, one-click, the limits ----
newsletter_flow
newsletter_links
newsletter_limits
newsletter_daily
newsletter_mail_fails
newsletter_storage_fails
newsletter_prune_rows

# --- 6. housekeeping (the cron handler) ----------------------------------------------
check "housekeeping runs" 200 "$(status "$(request cron GET '/__scheduled?cron=17+3+*+*+*')")"
check "housekeeping ran the handler" yes "$(body_has 'Ran scheduled event')"
sleep 1
check "housekeeping batch succeeds" 0 "$(grep -c 'prune:' "$WORK/wrangler-vars.log" || true)"
newsletter_prune

# --- 7. no mail provider: fail closed -------------------------------------------------
stop_worker
newsletter_slow_mail # 7a: a slow mail provider does not delay the answer
write_vars "$WORK/vars-nomail" no
start_worker "$WORK/vars-nomail"
r=$(post n /sign-in email=reader.none@example.com)
check "no mail provider: sign-in is refused" 503 "$(status "$r")"
check "error page Referrer-Policy" strict-origin "$(referrer_policy)"
r=$(request n GET /missing)
check "not-found page Referrer-Policy" strict-origin "$(referrer_policy)"
check "no mail provider: no pending cookie" no "$(grep -q '__Host-sign-in-pending' "$WORK/jars/n" 2>/dev/null && echo yes || echo no)"
newsletter_no_mail

# --- 7b. no rate-limit binding: the contact form is closed, and says so -------------
# The counter failure choice of the minute limit is Refuse. A copy of the config without
# the binding and without the build step (the build is done); wrangler resolves `main`
# and the other paths from the folder of the config, so they are absolute here.
stop_worker
python3 -I - "$WORK/nolimit.jsonc" <<'PY'
import re, sys
text = open("wrangler.jsonc").read()
text = re.sub(r'\n  "ratelimits": \[.*?\n  \],\n', "\n", text, flags=re.S)
text = re.sub(r'\n  "build": \{[^}]*\},', "", text)
text = text.replace('"main": "build/index.js"', '"main": "../../build/index.js"')
text = text.replace('"migrations_dir": "migrations"', '"migrations_dir": "../../migrations"')
assert '"ratelimits"' not in text and '"build"' not in text and "../../build" in text
open(sys.argv[1], "w").write(text)
PY
write_vars "$WORK/vars-nolimit" yes
start_worker "$PWD/$WORK/vars-nolimit" "$PWD/$WORK/state" "$WORK/nolimit.jsonc"
before=$(inbox count)
request nl GET /contact > /dev/null
nl_stamp=$(field form_stamp)
sleep 3
r=$(contact nl "$nl_stamp")
check "no rate-limit binding: the form is not sent" 503 "$(status "$r")"
check "no rate-limit binding: the page says try again later" yes "$(body_has 'Your message was not sent. Try again in a few minutes.')"
check "no rate-limit binding: nothing sent" "$before" "$(inbox count)"
sleep 1
check "no rate-limit binding: one log line" 1 "$(grep -c 'rate limit: no binding RATE_LIMIT_CONTACT' "$WORK/wrangler-vars-nolimit.log" || true)"
newsletter_no_limit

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
newsletter_no_table

echo "All $PASS checks passed. Request times: $TIMES"
