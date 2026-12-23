#!/usr/bin/env bash
# The helpers of the end-to-end test (sourced by e2e.sh, after serve.sh): checks,
# requests with one cookie jar per browser, and the mails in Mailpit.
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
# next_ip: a new client address for each call (a counter file, so it works in the
# subshells of $(...)); the minute limit of the contact form counts per client.
next_ip() {
  local n=$(( $(cat "$WORK/ipn" 2>/dev/null || echo 0) + 1 ))
  echo "$n" > "$WORK/ipn"
  echo "198.18.$n.7"
}
# contact_from IP JAR STAMP [field=value...]: a same-origin POST of the contact form
# from client IP; the default fields are valid, and a later field=value of the same
# name replaces one.
contact_from() {
  local ip="$1" jar="$2" stamp="$3"; shift 3
  local -a fields=("name=Ana Example" "email=Visitor@Example.com" \
    "message=Hello from the end-to-end test of the contact form.")
  for extra in "$@"; do
    local key="${extra%%=*}" kept=()
    for f in "${fields[@]}"; do [ "${f%%=*}" = "$key" ] || kept+=("$f"); done
    fields=("${kept[@]}" "$extra")
  done
  local args=(-H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" -H "CF-Connecting-IP: $ip" \
    --data-urlencode "form_stamp=$stamp")
  for field in "${fields[@]}"; do args+=(--data-urlencode "$field"); done
  request "$jar" POST /contact "${args[@]}"
}
# contact JAR STAMP [field=value...]: contact_from a new client address.
contact() { contact_from "$(next_ip)" "$@"; }
# fresh_minute: waits until the current minute has at least 15 s left. The local
# rate-limit binding of wrangler dev counts in windows that start at each full minute,
# so a burst of posts that crosses one starts to count again from zero.
fresh_minute() { while [ "$((10#$(date +%S)))" -gt 45 ]; do sleep 1; done; }
retry_after() { tr -d '\r' < "$WORK/headers" | sed -n 's/^retry-after: //Ip'; }
