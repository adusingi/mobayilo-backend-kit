#!/usr/bin/env bash
# Browser test of the Worker under `wrangler dev`: the code flow and the link
# flow in a real Chromium (Playwright), with the headers that a browser sends
# itself (`Origin`, `Sec-Fetch-Site`, `Referer`). curl sends the headers that
# a script gives it, so it cannot find a page header that changes them; this
# test can (for example `Referrer-Policy: no-referrer`, which makes Chromium
# send `Origin: null` on a form `POST`).
#
# Needs: what e2e.sh needs, `npm ci` done, and Chromium for Playwright
# (`npx playwright install chromium`). Files go under .wrangler/browser.
#
# Usage: bash scripts/browser.sh    (from examples/worker-starter)
# Ports: see scripts/serve.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

WORK=".wrangler/browser"
source scripts/serve.sh
start_mailpit
write_vars "$WORK/vars" yes
migrate
start_worker "$WORK/vars"
echo "Worker on $ORIGIN, Mailpit on $MAILPIT"
ORIGIN="$ORIGIN" MAILPIT="$MAILPIT" node scripts/browser.mjs
