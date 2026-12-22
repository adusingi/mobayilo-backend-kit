---
type: Guide
title: "passwordless-auth: the confirm page of a link"
description: How a host renders the confirm page of a sign-in link and its POST — the neutral page, the button, the headers (Referrer-Policy strict-origin), logs, mail scanners — and why it stops login CSRF.
tags: [rust, auth, passwordless, confirm-page]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:18:03+09:00" }
---

# The confirm page of a link

Part of the [passwordless-auth README](../README.md) (step 7 and 8).

The link must never sign in on a `GET`: mail scanners open links, and an attacker can
send the victim's browser to a page. For the `GET` of step 7 the host renders:

- No row (or an error): the same neutral "This link no longer works. Ask for a new
  one." page, status 200, for every cause (used, expired, superseded, attempts used
  up, wrong token, malformed link).
- Otherwise a page that names the address in large type, and a button that names it
  too: **"Sign in as a@example.com"** (HTML-escaped), with "If you did not ask for
  this, close this page." The button is a `<form method="post">` with the hidden
  fields `id`, `token`, `principal` and `nonce`. No script submits it.
- **Double-click tricks (review 10, L4).** Keep the button `disabled` until the page
  itself sees a user action (`pointermove` or `keydown` on the document), or about
  500 ms after the page has focus. A small inline script (allowed by a CSP nonce) only
  enables the button; it never submits the form.
- Headers on the page and its `POST`: `Referrer-Policy: strict-origin`,
  `Cache-Control: no-store`, `Content-Security-Policy: frame-ancestors 'none'`.
- **`Referrer-Policy: strict-origin` on every answer of the sign-in paths**, error
  pages too, and the same value in a `<meta name="referrer">` if the page has one. A
  `Referer` then holds only the origin, never the link token of the confirm page. Do
  not use `no-referrer`: with it a browser sends `Origin: null` on a form `POST`
  (Fetch standard, "append a request `Origin` header"; seen in Chromium), and
  `request_is_same_origin` refuses every form. curl does not show this; test the forms
  in a browser (`examples/worker-starter/scripts/browser.sh`).
- **No link token in logs.** Log neither the query string of the link nor the form
  body. On Cloudflare the platform can record the full URL: Workers Logs, `wrangler
  tail` and Logpush fields that hold the query (for example `ClientRequestURI`). Turn
  Workers Logs off for the Worker that serves the link (or for its sign-in routes),
  leave such fields out of Logpush jobs, and give log access to few people. Anyone who
  can read such a log holds a working link until it expires.
- **Mail scanners.** Some scanners open every link and some also submit the form of
  the page, from their own browser. That uses the challenge: the user's link and code
  then stop working, and the user must ask for a new email. The disabled button stops
  most scanners. Tell users who report "the link did not work" to ask again.
- **Clock difference.** `now` comes from the Worker, the redeem claim and the session
  expiry from the database. The two clocks can differ by a few seconds, so a proof a
  few seconds before or after the expiry can be refused or accepted. Do not use a
  lifetime of only a few seconds.

Why it stops login CSRF: an attacker can open his own link and learn `id`, `token`,
`principal` and his nonce, but a cross-site `POST` from the victim's browser carries no
`SameSite=Lax` cookie, so `reserve_link` binds a value that never matches. If he first
sends her browser to his page, her browser holds his new nonce, which he cannot read;
her own open page keeps its own cookie (one per challenge). Only the newest confirm
page of a link works.
