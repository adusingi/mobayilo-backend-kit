#!/usr/bin/env bash
# The helpers of the newsletter tests (sourced by e2e.sh after e2e-lib.sh): the mails
# in Mailpit, the rows of the local D1, the unsubscribe link, and the forms.
#
# The confirmation email goes out after the answer (wait_until), so a test never
# counts mails right after a request. `news_mail TO link` polls Mailpit for at most
# 15 s. A check that no email came first calls `settle`: it subscribes a new address
# and waits until that email has arrived, then 1 s more. Every email of an earlier
# request was then sent before it, so a count after `settle` is final.

ANSWER="If this address is not on the list yet, we sent a link to confirm it."
CONSENT="I want to get the newsletter by email. I can unsubscribe at any time with the link in each newsletter."
LINK_HEADERS="strict-origin noindex no-store strict-origin"
VERSION="2026-12-v1" # the consent version of the confirm page (CONSENT_VERSION)

# stamps_for N: makes sure that the pool holds at least N stamps of the newsletter form
# of the running Worker, each at least 3 s old (it makes the missing ones and N + 25
# more, then waits 3 s once).
stamps_for() {
  local pool="$WORK/stamps" have
  have=0; [ -f "$pool" ] && have=$(wc -l < "$pool")
  [ "$have" -ge "$1" ] && return
  for _ in $(seq 1 $(($1 - have + 25))); do
    curl -sk "$ORIGIN/newsletter" | sed -n 's/.*name="form_stamp" value="\([^"]*\)".*/\1/p'
  done >> "$pool"
  sleep 3
}
# stamp: one stamp from the pool. Each stamp sends once (the daily limits of
# forms::sql::record), so every subscribe takes its own.
stamp() {
  stamps_for 1
  head -n 1 "$WORK/stamps"
  tail -n +2 "$WORK/stamps" > "$WORK/stamps.rest" && mv "$WORK/stamps.rest" "$WORK/stamps"
}
# new_stamps: forgets the stamps of the pool (after a start with another key)
new_stamps() { rm -f "$WORK/stamps"; }

# news_mail TO KIND: "count" of the mails to TO (no wait), or of the newest one (wait
# at most 15 s) the confirm "link", the "subject", or "links" (each https link of the
# text and of the HTML, sorted, without repeats)
news_mail() {
  python3 -I - "$MAILPIT" "$1" "$2" <<'PY'
import json, re, sys, time, urllib.parse, urllib.request
base, to, kind = sys.argv[1:4]
def search():
    query = urllib.parse.quote(f'to:"{to}"')
    found = json.load(urllib.request.urlopen(f"{base}/api/v1/search?query={query}"))
    # Mailpit matches a part of the address; keep only the exact one.
    return [m for m in found.get("messages") or []
            if any(a["Address"].lower() == to for a in m["To"])]
messages = search()
if kind == "count":
    sys.exit(print(len(messages)))
deadline = time.time() + 15
while not messages and time.time() < deadline:
    time.sleep(0.2)
    messages = search()
if not messages:
    sys.exit(print(""))
message = json.load(urllib.request.urlopen(f"{base}/api/v1/message/{messages[0]['ID']}"))
if kind == "subject":
    sys.exit(print(message["Subject"]))
if kind == "links":
    found = re.findall(r"https://[^\s\"'<>]+", message["Text"] + message["HTML"])
    sys.exit(print(" ".join(sorted(set(found)))))
match = re.search(r"(https://\S+/newsletter/confirm\?t=[0-9a-f]{64})", message["Text"])
print(match.group(1) if match else "")
PY
}

# settle: makes the mail counts final (see the top of this file).
settle() {
  local n; n=$(( $(cat "$WORK/settle" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$WORK/settle"
  local to="settle$n@example.com"
  subscribe "$(next_ip)" settle "$(stamp)" "email=$to" "name=" > /dev/null
  [ -n "$(news_mail "$to" link)" ] || { echo "FAIL settle: no email to $to in 15 s"; exit 1; }
  sleep 1
}

# db SQL: the values of the rows of one query on the local D1 of the running Worker,
# separated by spaces
db() {
  CI=true npx wrangler d1 execute DB --local --persist-to "${DB_STATE:-$WORK/state}" --json \
    --command "$1" 2> "$WORK/db.log" | python3 -I -c 'import json, sys
rows = json.load(sys.stdin)[0]["results"]
print(" ".join(str(v) for row in rows for v in row.values()))'
}
# The table is keyed by the inbox (`mailbox`): lowercase, without a +tag.
state_of() { db "SELECT state FROM newsletter_subscribers WHERE mailbox = '$1'"; }
id_of() { db "SELECT id FROM newsletter_subscribers WHERE mailbox = '$1'"; }

# unsubscribe_url ID [VARS]: the link that an app puts in each newsletter email
# (`keys.unsubscribe_url`), made here from the master key of VARS (default $WORK/vars)
# with the derivation of the crate (HKDF-SHA256, then HMAC-SHA256 over the list and the
# id), so the test does not need a route that gives it.
unsubscribe_url() {
  python3 -I - "$(sed -n 's/^AUTH_MASTER_KEY=//p' "${2:-$WORK/vars}")" "$1" "$ORIGIN" <<'PY'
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

# form_action: the action of the form in the last body (HTML entities decoded)
form_action() {
  python3 -I -c 'import html, re, sys
m = re.search(r"<form method=\"post\" action=\"([^\"]*)\"", open(sys.argv[1]).read())
print(html.unescape(m.group(1)) if m else "")' "$WORK/body"
}
# input_value NAME: the value of the input NAME in the last body
input_value() {
  python3 -I -c 'import html, re, sys
m = re.search(r"<input[^>]*\bname=\"%s\"[^>]*\bvalue=\"([^\"]*)\"" % sys.argv[1], open(sys.argv[2]).read())
print(html.unescape(m.group(1)) if m else "")' "$1" "$WORK/body"
}

# confirm_post JAR [NAME [VERSION]]: the button of the confirm page in the last body,
# as a browser sends it on a strict-origin page: the form action, its stamp, the name
# field (NAME, or the value that the page filled in) and the hidden consent version
# (VERSION, or the value of the page; "-" leaves the field out).
confirm_post() {
  local jar="$1" action stamp name version
  action=$(form_action); stamp=$(field form_stamp)
  if [ $# -gt 1 ]; then name="$2"; else name=$(input_value name); fi
  if [ $# -gt 2 ]; then version="$3"; else version=$(field consent_version); fi
  local args=(-H "Origin: $ORIGIN" -H "Sec-Fetch-Site: same-origin" \
    --data-urlencode "form_stamp=$stamp" --data-urlencode "name=$name")
  [ "$version" = "-" ] || args+=(--data-urlencode "consent_version=$version")
  request "$jar" POST "$action" "${args[@]}"
}

# one_click URL [curl args...]: a POST from a mail client: no cookie, no jar
one_click() {
  local url="$1"; shift
  curl -sk -o "$WORK/body" -D "$WORK/headers" -w '%{http_code} %{redirect_url}' -X POST "$@" "$url"
}

header_of() { tr -d '\r' < "$WORK/headers" | sed -n "s/^$1: //Ip"; }
# link_headers: "<Referrer-Policy> <X-Robots-Tag> <Cache-Control> <meta referrer>" of the answer
link_headers() {
  local meta
  meta=$(sed -n 's/.*<meta name="referrer" content="\([^"]*\)">.*/\1/p' "$WORK/body")
  echo "$(header_of referrer-policy) $(header_of x-robots-tag) $(header_of cache-control) $meta"
}
# answer_of R: the status and a digest of the body of the last answer
answer_of() { echo "$(status "$1") $(shasum -a 256 < "$WORK/body" | cut -c1-16)"; }
says_sent() { grep -qiwE 'sent|on its way' "$WORK/body" && echo yes || echo no; }
# log_has FILE TEXT [SECONDS]: polls FILE for at most SECONDS (default 10); "yes" when
# TEXT appears
log_has() {
  for _ in $(seq 1 $((${3:-10} * 5))); do grep -qF -- "$2" "$1" && { echo yes; return; }; sleep 0.2; done
  echo no
}
