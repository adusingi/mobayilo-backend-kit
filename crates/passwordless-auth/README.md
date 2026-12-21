---
type: Guide
title: passwordless-auth
description: Passwordless sign-in for Rust and Cloudflare Workers — a six-digit code and a link token kept only as keyed digests, an attempt reserved before every comparison, the D1 and SQLite storage contract and fail-closed send limits.
tags: [rust, auth, passwordless, cloudflare-workers, d1, sqlite]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:06:09+09:00" }
---

# passwordless-auth

Passwordless sign-in: the user types an email address, gets a six-digit code and a
link, and proves the email with one of them. The crate is pure (no I/O, no database
dependency). It gives the cryptography, the policy and the exact SQL; the host runs
the SQL with its own driver and sends the email.

It builds for `wasm32-unknown-unknown` (Cloudflare Workers) with no feature flag and
no C compiler: the crypto is RustCrypto (`hkdf`, `hmac`, `sha2`, `subtle`), and the
random source is `getrandom`, which uses `crypto.getRandomValues` on that target.

## What it guarantees

- **Defaults (map decision D3).** 6-digit code, uniform over `000000`–`999999`
  (rejection sampling, no modulo bias, leading zeros kept); 10-minute lifetime;
  5 attempts; single use.
- **At most 5 comparisons per challenge, also on D1.** A proof is compared only on
  a reserved attempt. The reservation is one guarded `UPDATE … SET attempts =
  attempts + 1 … WHERE attempts < attempt_limit … RETURNING`; no statement takes an
  attempt back. Parallel requests each need their own slot. Every presented proof
  uses a slot, right or wrong: a right code that arrives after 5 other proofs, or
  whose redemption then fails, has spent its slot. That is the price of the bound.
- **The code works only in the browser that asked.** `issue` makes a pending-session
  token for the asking browser; the challenge row keeps its SHA-256. The code
  reservation finds the row by that digest, so a code from another browser is
  never compared and reveals nothing.
- **A link works in any browser, only through a confirm page** that shows the email
  address and needs a click (see "The confirm page" below).
- **One refusal.** No slot, wrong browser, wrong or malformed proof, expiry and a
  lost claim all give the same `Verdict::Refused` or "no row". There is no reply
  that means "right code, wrong browser".
- **Only keyed digests are stored.** HMAC-SHA256 with keys that HKDF-SHA256
  derives from one 32-byte master key per app. Code and link keys differ, so a
  code never verifies as a link. Each digest is bound to the app, purpose,
  principal and challenge id. Session tokens are stored as SHA-256.
- **Constant-time comparison** with `subtle`, for proofs and for CSRF state
  (`csrf_matches`).
- **Atomic single use.** Issue and redemption are each one atomic batch. Two
  parallel redemptions (code + code, code + link) create exactly one session.
- **Send limits that fail closed, inside the issue batch**: a refused send issues
  no challenge. One client cannot lock an address out (see "Send limits").
- No `Debug`, `Display` or serialization on keys, secrets, records, reservations
  or SQL values.

## Frozen values

The HKDF salt `passwordless-auth.v1`, the HKDF info strings and the digest domain
tags are **frozen from the first release tag**. A change makes every stored digest
unusable. The test `digests_match_the_known_answers` pins them.

## Use it in a Worker with D1

D1 has no interactive transaction: each statement or `batch` is one atomic unit,
and other requests run between units. The contract is built for that. The
statements are in the `sql` module, as constants (numbered parameters `?1`,
`?2`, ...) and as functions that return each statement with its parameters in
order. A D1 adapter is one function:

```rust
// Sketch for the `worker` crate; ticket 05 builds the example Worker.
fn prepare(db: &D1Database, statement: &sql::Statement<'_>) -> worker::Result<D1PreparedStatement> {
    let values: Vec<JsValue> = statement.params().iter().map(|value| match *value {
        sql::Value::Null => JsValue::NULL,
        sql::Value::Integer(n) => JsValue::from_f64(n as f64), // all below 2^53
        sql::Value::Text(text) => JsValue::from_str(text),
        sql::Value::Blob(bytes) => js_sys::Uint8Array::from(bytes).into(),
    }).collect();
    db.prepare(statement.sql()).bind(&values)
}
```

Integers are Unix seconds, counters and reservation markers. Markers are below 2^53,
so a JavaScript number holds each of them exactly; read them back as numbers.

1. **Schema.** Put `sql::SCHEMA` in a D1 migration and apply it.
2. **Keys.** Store a random 32-byte master key as a Worker secret (one per app;
   never shared between apps). Build `ChallengeKeys::new(&master)` per request.
3. **Issue ("send me a code").** Normalize the address (trim, lowercase) and the
   client (for example the `CF-Connecting-IP` value, or its IPv6 /64).
   `issue(&keys, ChallengePolicy::default(), app, principal, purpose, now)` gives the
   record, the secrets and the `PendingSession`. Run
   `db.batch(sql::issue(&record, &SendSubject { limits, address_digest, client_digest },
   previous_pending, now))` with `keys.limit_subject(app, "address", addr)` and
   `keys.limit_subject(app, "client", client)`; `previous_pending` is
   `session_digest` of the pending cookie that the browser already has, if any (its
   challenge stops working). Pass `Ok(changes of statement 1)` or the error to
   `limits.decide(..)`. On `Refuse`: send nothing, and show the same neutral
   message as on success.
4. **Pending cookie.** On `Send`, set `pending.token()` in a `Secure; HttpOnly;
   SameSite=Lax; Path=/sign-in` cookie with `Max-Age` equal to the challenge
   lifetime.
5. **Send** the code and a link (`/sign-in/link?id=<identifier>&token=<link>`) with
   your mail crate. Do not log them; drop `DeliverySecrets` after sending.
6. **Code form (same browser only).** On the `POST` of the code:
   `let reserve = sql::reserve_code(app, purpose, &session_digest(cookie), code, now)?`.
   Run `reserve.statement()` as ONE statement. No row: refuse. One row: build a
   `ReservedRow` from its columns, then
   `evaluate(&keys, reserve.reserved(row)?, fresh_now)`, where `fresh_now` is read
   after the statement returned. `Verdict::Refused`: refuse. `Verdict::Proven(p)`: go
   to step 8.
7. **Link (any browser, through the confirm page).** `GET /sign-in/link` renders the
   confirm page (below) with the principal from
   `sql::select_link_target(app, purpose, id, now)`. Its `POST` runs
   `sql::reserve_link(app, purpose, id, token, shown_principal, now)` and then the
   same steps as the code form.
8. **Redeem.** Make a new session token and CSRF state (32 random bytes each). Run
   `db.batch(sql::redeem(&proposal, &SessionRotation { .. }))` as **one** batch. The
   sign-in succeeded only if the batch did not fail and its first result has one
   row. Only then set the session cookie, and delete the pending cookie.
9. **Signed-in check.** `sql::select_signed_in_session(app, &session_digest(token), now)`;
   compare the posted CSRF state with `csrf_matches(&stored, &posted)`.
10. **Housekeeping.** Run `db.batch(sql::prune(now))` from a cron trigger: it deletes
    old challenges, sends, and expired or retired sessions with their causes.

Every refusal of steps 6 to 8 shows one neutral message, for example "This code or
link does not work. Check it, or ask for a new one." Do not tell the user how many
attempts are left.

The three redeem statements: (1) the claim — `UPDATE … WHERE consumed_at IS NULL AND
expires_at > ? … RETURNING principal, expires_at`; (2) insert the signed-in session,
whose expiry is the host's requested expiry; (3) insert the authentication cause (one
per challenge). Steps 2 and 3 select the claim that step 1 wrote (`claim_digest`), so
they do nothing when the claim fails, and the batch needs no branch. The claim fails
only when the challenge is already consumed or expired, so its refusal reveals
nothing that can still be used.

`examples/passwordless-sqlite` runs every statement on real SQLite. It runs the
reservation, the comparison and the redeem batch as separate units, as on D1, and
its tests model D1 with 1 000 interleaved requests.

## The confirm page

The link must never sign in on a `GET`: mail scanners open links, and a page that
signs in without a look at the address allows login CSRF (an attacker makes the
victim sign in to the attacker's account). The host renders, for
`GET /sign-in/link?id=…&token=…`:

- When `select_link_target` returns no row: the same neutral "This link no longer
  works. Ask for a new one." page, with status 200, for every cause.
- Otherwise a page with the heading "Sign in as **<email address>**?", where the
  address is the one that the principal stands for, HTML-escaped; one button,
  "Sign in"; and one line, "If you did not ask for this, close this page." The button
  is a `<form method="post">` with hidden fields `id`, `token` and
  `principal` (the shown principal). No script submits it.
- Response headers on that page and its `POST`: `Referrer-Policy: no-referrer`,
  `Cache-Control: no-store`, `Content-Security-Policy: frame-ancestors 'none'` (no
  clickjacking of the button), and no logging of the query string or form body.

The `POST` passes the posted principal to `reserve_link`; a principal that is not the
challenge's reserves nothing. The code has no confirm page: it works only with the
pending cookie of the browser that asked.

## Send limits

`SendLimits::default()`: 3 emails per address **and client** per hour and 10 per day;
10 per client per hour and 50 per day; 3 different clients per address per day (a
client that already caused an email that day is not new). So one client cannot use up
another client's budget for an address, and one address gets at most 30 emails a day.
A request from another browser does not cancel the owner's code: only the same
browser's previous challenge is superseded.

Remaining risk: an attacker with 3 clients can block a **new** client of the owner
from asking for that address for up to a day. The owner's client that asked earlier
the same day keeps its budget.

## Threat notes

- **Guessing.** At most 5 comparisons per challenge. An attacker can only guess on
  challenges bound to his own browser, and the send limits allow at most 30 such
  challenges per address per day: at most 150 guesses in 10⁶ per address per day.
  Parallel requests do not raise this (see the D1 model tests).
- **Stolen code.** Useless without the asking browser's pending cookie; it is never
  compared without it.
- **Stolen link.** A link is a bearer credential for 10 minutes, single use: whoever
  has it can sign in after the confirm click. Keep it out of logs (no query-string
  logging on the link route, `Referrer-Policy: no-referrer`). The challenge id alone
  shows the principal on the confirm page, but it is only in the link.
- **Database leak.** Digests are keyed: without the master key a leaked row does
  not let anyone test a code. Session rows hold SHA-256 digests of 256-bit tokens.
- **Session fixation.** Sign-in always makes a new token; the pending token dies
  with the consumed challenge.
- **Timing.** The proof comparison is constant-time. A proven proof runs the redeem
  batch and a wrong one does not, so the time can show that a proof was right; it
  shows that only when the sign-in succeeded or the challenge was already used up.
- **Replay.** A consumed challenge stays consumed; after pruning, the row is gone
  and the reservation finds nothing.
- **Enumeration.** Use one neutral message for every outcome of the send step.

## What the host must do itself

- Generate, store and rotate the master key; use a different key per app.
- Normalize the email address and choose the client identifier.
- Run each statement as one unit and each batch as one D1 `batch` (or one SQLite
  transaction); never split a batch, and never put the reservation and the redeem
  batch in one transaction (a rollback would refund the attempt).
- Use a correct clock (`Date.now()` on a Worker) for `now`, taken just before the
  statements; read it again after the reservation returns, for `evaluate`.
- Set cookies with `Secure`, `HttpOnly`, `SameSite`; check the CSRF state of the
  signed-in session on every state-changing form, with `csrf_matches`.
- Render the confirm page as described above.
- Send the email, and log nothing secret: no code, link, token or digest.

## Build, test, size

- `cargo test -p passwordless-auth -p passwordless-sqlite`
- `cargo clippy -p passwordless-auth --lib --target wasm32-unknown-unknown -- -D warnings`
- Wasm size: a smoke module that issues and evaluates one challenge is about 60 KB
  after `wasm-bindgen` (release profile, no `wasm-opt`), measured before ticket 08.
  The CPU time on a Worker is measured in ticket 05.
