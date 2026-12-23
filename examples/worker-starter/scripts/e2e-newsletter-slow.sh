#!/usr/bin/env bash
# The newsletter, part 4 (sourced by e2e.sh after e2e-newsletter-fail.sh): a slow mail
# provider (scripts/slow-mail.py, in front of Mailpit) on SLOW_MAIL_PORT. At 3 s it
# does not delay the subscribe, and the email still goes out. At 12 s the time limit of
# each send (10 s) stops the send: the subscribe still answers at once and a log line
# comes; sign-in and the contact form say that the send is not confirmed (section 7a).

# start_slow DELAY: the slow mail provider, answering after DELAY seconds
start_slow() {
  need_free_ports "slow mail" "$SLOW_MAIL_PORT"
  python3 -I scripts/slow-mail.py "$SLOW_MAIL_PORT" "$MAILPIT" "$1" "$WORK/slow-mail.log" \
    > "$WORK/slow-mail.out" 2>&1 &
  SLOW_PID="$!"
  PIDS+=("$SLOW_PID") # the cleanup of serve.sh stops it when a check fails
  wait_ready "slow mail" "$SLOW_PID" "$WORK/slow-mail.out" curl -sf -o /dev/null "http://127.0.0.1:$SLOW_MAIL_PORT/livez"
}
stop_slow() {
  { stop_group "$SLOW_PID"; wait "$SLOW_PID"; } 2> /dev/null || true
  local keep=() pid
  for pid in "${PIDS[@]}"; do [ "$pid" = "$SLOW_PID" ] || keep+=("$pid"); done
  PIDS=(${keep[@]+"${keep[@]}"})
}

# slow_subscribe TO: a subscribe of TO; prints "<status> <seconds>"
slow_subscribe() {
  curl -sk -o "$WORK/body" -w '%{http_code} %{time_total}' -X POST -H "Origin: $ORIGIN" \
    -H "Sec-Fetch-Site: same-origin" -H "CF-Connecting-IP: $(next_ip)" --data-urlencode "form_stamp=$(stamp)" \
    --data-urlencode "email=$1" --data-urlencode "consent=yes" "$ORIGIN/newsletter"
}
faster_than() { python3 -I -c 'import sys; print("yes" if float(sys.argv[1]) < float(sys.argv[2]) else "no")' "$1" "$2"; }

newsletter_slow_mail() {
  start_slow 3
  sed "s|^MAILPIT_URL=.*|MAILPIT_URL=http://127.0.0.1:$SLOW_MAIL_PORT|" "$WORK/vars" > "$WORK/vars-slow"
  start_worker "$WORK/vars-slow"
  local log="$WORK/wrangler-vars-slow.log" out
  out=$(slow_subscribe slow.news@example.com)
  check "slow mail provider: the answer" "200 yes" "${out%% *} $(body_has "$ANSWER")"
  check "slow mail provider: the answer took less than 1.5 s (3 s delay)" yes "$(faster_than "${out##* }" 1.5)"
  check "slow mail provider: the email still goes out" yes "$([ -n "$(news_mail slow.news@example.com link)" ] && echo yes || echo no)"
  check "slow mail provider: the provider got one request" 1 "$(grep -c '^sent' "$WORK/slow-mail.log" || true)"

  # 12 s: longer than the time limit of a send (10 s).
  stop_slow
  start_slow 12
  out=$(slow_subscribe stuck.news@example.com)
  check "stuck mail provider: the answer" "200 yes" "${out%% *} $(body_has "$ANSWER")"
  check "stuck mail provider: the answer took less than 1.5 s (12 s delay)" yes "$(faster_than "${out##* }" 1.5)"
  check "stuck mail provider: the send is stopped, with a log line" yes "$(log_has "$log" 'mail: the send was stopped after 10000 ms' 20)"
  check "stuck mail provider: the newsletter log line" yes "$(log_has "$log" 'newsletter: confirmation email not sent (unknown)')"
  check "stuck mail provider: the log has no address" 0 "$(grep -c 'stuck.news' "$log" || true)"
  r=$(post slowsign /sign-in email=stuck.signin@example.com)
  check "stuck mail provider: sign-in gives 503" 503 "$(status "$r")"
  check "stuck mail provider: sign-in does not say that it failed for sure" yes "$(body_has 'We could not confirm that the sign-in email was sent.')"
  request slowcontact GET /contact > /dev/null
  local contact_stamp; contact_stamp=$(field form_stamp)
  sleep 3
  r=$(contact slowcontact "$contact_stamp")
  check "stuck mail provider: the contact form gives 503" 503 "$(status "$r")"
  check "stuck mail provider: the contact page says not confirmed" yes "$(body_has 'We could not confirm that your message was sent.')"
  stop_slow # first: stop_worker stops the newest process of PIDS
  stop_worker
}
