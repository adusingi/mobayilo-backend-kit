#!/usr/bin/env bash
# Shared start-up of the local tests (sourced by e2e.sh and browser.sh):
# Mailpit and `wrangler dev` (local mode, no Cloudflare login) with a fresh
# local D1 under $WORK. Every port can be set, so two runs do not collide:
#
#   E2E_PORT (8790)            the Worker, https
#   E2E_INSPECTOR_PORT (9229)  the inspector of wrangler dev
#   E2E_MAILPIT_PORT (18025)   the Mailpit HTTP API
#   E2E_SMTP_PORT (port + 1)   the Mailpit SMTP port (the Worker never uses SMTP)
#   E2E_SLOW_MAIL_PORT (Mailpit port + 2)  the slow mail provider of e2e.sh
#
# The caller sets WORK (a directory under .wrangler) before it sources this file.

PORT="${E2E_PORT:-8790}"
INSPECTOR_PORT="${E2E_INSPECTOR_PORT:-9229}"
MAILPIT_PORT="${E2E_MAILPIT_PORT:-18025}"
SMTP_PORT="${E2E_SMTP_PORT:-$((MAILPIT_PORT + 1))}"
SLOW_MAIL_PORT="${E2E_SLOW_MAIL_PORT:-$((MAILPIT_PORT + 2))}"
ORIGIN="https://localhost:${PORT}"
MAILPIT="http://127.0.0.1:${MAILPIT_PORT}"
command -v mailpit >/dev/null || { echo "Mailpit is not installed (brew install mailpit)"; exit 1; }

rm -rf "$WORK" && mkdir -p "$WORK"
PIDS=()
set -m # each background job gets its own process group, so a stop reaches its children

# stop_group PID: stops the process group of PID and waits until no process of it is
# left (at most 15 s, then SIGKILL), so the next run finds its ports free.
stop_group() {
  kill -- "-$1" 2>/dev/null || kill "$1" 2>/dev/null || true
  for _ in $(seq 1 150); do
    kill -0 -- "-$1" 2>/dev/null || kill -0 "$1" 2>/dev/null || return 0
    sleep 0.1
  done
  echo "process group $1 did not stop in 15 s; sending SIGKILL" >&2
  kill -9 -- "-$1" 2>/dev/null || kill -9 "$1" 2>/dev/null || true
}
cleanup() { for pid in ${PIDS[@]+"${PIDS[@]}"}; do stop_group "$pid"; done; PIDS=(); }
trap cleanup EXIT

# port_free PORT: true when nothing listens on 127.0.0.1:PORT or [::1]:PORT.
port_free() {
  ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null && ! (exec 3<>"/dev/tcp/::1/$1") 2>/dev/null
}
# need_free_ports NAME PORT...: stops with a clear message when a port is in use.
need_free_ports() {
  local name="$1"; shift
  for port in "$@"; do
    port_free "$port" || { echo "$name: port $port is already in use; stop what listens there or set another port (scripts/serve.sh)"; exit 1; }
  done
}
# wait_ready NAME PID LOG COMMAND...: runs COMMAND until it succeeds (at most 120 s);
# stops with the log when the process PID has ended or the time is over.
wait_ready() {
  local name="$1" pid="$2" log="$3"; shift 3
  for _ in $(seq 1 240); do
    "$@" && return 0
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "$name stopped before it answered; the end of $log:"; tail -n 20 "$log"; exit 1
    fi
    sleep 0.5
  done
  echo "$name did not answer in 120 s; see $log"; exit 1
}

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

start_mailpit() {
  need_free_ports Mailpit "$MAILPIT_PORT" "$SMTP_PORT"
  mailpit --listen "127.0.0.1:${MAILPIT_PORT}" --smtp "127.0.0.1:${SMTP_PORT}" \
    --database "$WORK/mailpit.db" > "$WORK/mailpit.log" 2>&1 &
  PIDS+=("$!")
  wait_ready Mailpit "$!" "$WORK/mailpit.log" curl -sf -o /dev/null "$MAILPIT/livez"
}

migrate() { # every migration of migrations/, as `wrangler d1 migrations apply` runs them
  CI=true npx wrangler d1 migrations apply DB --local --persist-to "$WORK/state" > "$WORK/migrate.log" 2>&1
}

start_worker() { # $1 = vars file, $2 = D1 state (default $WORK/state), $3 = config
  # (default wrangler.jsonc); log $WORK/wrangler-<vars>.log
  local log state="${2:-$WORK/state}" config="${3:-wrangler.jsonc}"
  log="$WORK/wrangler-$(basename "$1").log"
  need_free_ports "wrangler dev" "$PORT" "$INSPECTOR_PORT"
  npx wrangler dev --config "$config" --local-protocol https --port "$PORT" --inspector-port "$INSPECTOR_PORT" \
    --env-file "$1" --persist-to "$state" --test-scheduled \
    --show-interactive-dev-session=false > "$log" 2>&1 &
  PIDS+=("$!")
  wait_ready "wrangler dev" "$!" "$log" curl -sk -o /dev/null "$ORIGIN/"
}

stop_worker() { # stops the Worker of the last start_worker and waits until it has ended
  local last=$((${#PIDS[@]} - 1))
  stop_group "${PIDS[$last]}"
  unset "PIDS[$last]"
}
