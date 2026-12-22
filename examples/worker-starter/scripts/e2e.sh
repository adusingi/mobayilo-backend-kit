#!/usr/bin/env bash
# End-to-end test of the Worker under `wrangler dev` (local mode, no
# Cloudflare login): code flow, link flow, five wrong codes, sign-out,
# sign-out everywhere, and mail that is not configured.
#
# Needs: node/npm (`npm install` done), worker-build, curl, python3, openssl
# and Mailpit (https://mailpit.axllent.org). Every file it writes is under
# .wrangler/e2e (git-ignored); your own .dev.vars is never read or changed.
#
# Usage: bash scripts/e2e.sh        (from examples/worker-starter)
set -euo pipefail
cd "$(dirname "$0")/.."

PORT="${E2E_PORT:-8790}"
MAILPIT_PORT="${E2E_MAILPIT_PORT:-18025}"
ORIGIN="https://localhost:${PORT}"
WORK=".wrangler/e2e"
MAILPIT="http://127.0.0.1:${MAILPIT_PORT}"
command -v mailpit >/dev/null || { echo "Mailpit is not installed (brew install mailpit)"; exit 1; }

rm -rf "$WORK" && mkdir -p "$WORK/jars"
TIMES="$WORK/times.tsv"
: > "$TIMES"
PIDS=()
cleanup() { for pid in "${PIDS[@]}"; do kill -- "-$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true; done; }
trap cleanup EXIT
set -m # each background job gets its own process group, so cleanup stops its children

write_vars() { # $1 = file, $2 = with mail (yes/no)
  {
    echo "APP_DEPLOYMENT=development"
    echo "APP_ORIGIN=${ORIGIN}"
    echo "AUTH_MASTER_KEY=$(openssl rand -hex 32)"
    echo 'EMAIL_FROM_NAME="Worker Starter"'
    if [ "$2" = yes ]; then
      echo "MAILPIT_ENABLED=true"
      echo "MAILPIT_URL=${MAILPIT}"
    fi
  } > "$1"
}

start_worker() { # $1 = vars file; the log is $WORK/wrangler-<vars file name>.log
  npx wrangler dev --local-protocol https --port "$PORT" --env-file "$1" \
    --persist-to "$WORK/state" --test-scheduled --show-interactive-dev-session=false > "$WORK/wrangler-$(basename "$1").log" 2>&1 &
  PIDS+=("$!")
  for _ in $(seq 1 120); do
    curl -sk -o /dev/null "$ORIGIN/" && return 0
    sleep 1
  done
  echo "wrangler dev did not start; see $WORK/wrangler-$(basename "$1").log"; exit 1
}

stop_worker() { local pid="${PIDS[${#PIDS[@]}-1]}"; kill -- "-$pid" 2>/dev/null || true; unset 'PIDS[${#PIDS[@]}-1]'; sleep 2; }

PASS=0
check() { # $1 = name, $2 = expected, $3 = actual
  if [ "$2" = "$3" ]; then PASS=$((PASS + 1)); echo "ok   $1"; else echo "FAIL $1: expected '$2', got '$3'"; exit 1; fi
}

# request JAR METHOD PATH [curl args...]: prints "<status> <location>", body in $WORK/body
request() {
  local jar="$WORK/jars/$1" method="$2" path="$3"; shift 3
  local out
  out=$(curl -sk -X "$method" -b "$jar" -c "$jar" -o "$WORK/body" \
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

# --- start Mailpit and the Worker -------------------------------------------
mailpit --listen "127.0.0.1:${MAILPIT_PORT}" --smtp "127.0.0.1:$((MAILPIT_PORT + 1))" \
  --database "$WORK/mailpit.db" > "$WORK/mailpit.log" 2>&1 &
PIDS+=("$!")
write_vars "$WORK/vars" yes
CI=true npx wrangler d1 migrations apply DB --local --persist-to "$WORK/state" > "$WORK/migrate.log" 2>&1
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
check "no mail provider: no pending cookie" no "$(grep -q '__Host-sign-in-pending' "$WORK/jars/n" 2>/dev/null && echo yes || echo no)"

echo "All $PASS checks passed. Request times: $TIMES"
