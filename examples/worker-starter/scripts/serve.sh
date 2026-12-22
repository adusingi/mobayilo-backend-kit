#!/usr/bin/env bash
# Shared start-up of the local tests (sourced by e2e.sh and browser.sh):
# Mailpit and `wrangler dev` (local mode, no Cloudflare login) with a fresh
# local D1 under $WORK. Every port can be set, so two runs do not collide:
#
#   E2E_PORT (8790)            the Worker, https
#   E2E_INSPECTOR_PORT (9229)  the inspector of wrangler dev
#   E2E_MAILPIT_PORT (18025)   the Mailpit HTTP API
#   E2E_SMTP_PORT (port + 1)   the Mailpit SMTP port (the Worker never uses SMTP)
#
# The caller sets WORK (a directory under .wrangler) before it sources this file.

PORT="${E2E_PORT:-8790}"
INSPECTOR_PORT="${E2E_INSPECTOR_PORT:-9229}"
MAILPIT_PORT="${E2E_MAILPIT_PORT:-18025}"
SMTP_PORT="${E2E_SMTP_PORT:-$((MAILPIT_PORT + 1))}"
ORIGIN="https://localhost:${PORT}"
MAILPIT="http://127.0.0.1:${MAILPIT_PORT}"
command -v mailpit >/dev/null || { echo "Mailpit is not installed (brew install mailpit)"; exit 1; }

rm -rf "$WORK" && mkdir -p "$WORK"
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

start_mailpit() {
  mailpit --listen "127.0.0.1:${MAILPIT_PORT}" --smtp "127.0.0.1:${SMTP_PORT}" \
    --database "$WORK/mailpit.db" > "$WORK/mailpit.log" 2>&1 &
  PIDS+=("$!")
}

migrate() { # every migration of migrations/, as `wrangler d1 migrations apply` runs them
  CI=true npx wrangler d1 migrations apply DB --local --persist-to "$WORK/state" > "$WORK/migrate.log" 2>&1
}

start_worker() { # $1 = vars file; the log is $WORK/wrangler-<vars file name>.log
  npx wrangler dev --local-protocol https --port "$PORT" --inspector-port "$INSPECTOR_PORT" \
    --env-file "$1" --persist-to "$WORK/state" --test-scheduled \
    --show-interactive-dev-session=false > "$WORK/wrangler-$(basename "$1").log" 2>&1 &
  PIDS+=("$!")
  for _ in $(seq 1 120); do
    curl -sk -o /dev/null "$ORIGIN/" && return 0
    sleep 1
  done
  echo "wrangler dev did not start; see $WORK/wrangler-$(basename "$1").log"; exit 1
}

stop_worker() { local pid="${PIDS[${#PIDS[@]}-1]}"; kill -- "-$pid" 2>/dev/null || true; unset 'PIDS[${#PIDS[@]}-1]'; sleep 2; }
