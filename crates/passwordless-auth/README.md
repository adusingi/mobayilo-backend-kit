---
type: Guide
title: passwordless-auth
description: Passwordless sign-in for Rust and Cloudflare Workers — a six-digit code and a link token kept only as keyed digests, an attempt reserved before every comparison, a confirm page bound to its browser, the D1 and SQLite storage contract and fail-closed send limits.
tags: [rust, auth, passwordless, cloudflare-workers, d1, sqlite]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:18:38+09:00" }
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
  5 attempts for the code and, separately, 5 for the link; single use.
- **At most 5 code comparisons per challenge, also on D1.** A proof is compared only
  on a reserved attempt: one guarded `UPDATE … SET attempts = attempts + 1 … WHERE
  attempts < attempt_limit … RETURNING`. No statement takes an attempt back. Every
  presented proof uses a slot, right or wrong.
- **The code works only in the browser that asked** (its pending cookie). A code
  from another browser is never compared.
- **A link works in any browser, only through a confirm page, and only in the
  browser that opened that page.** Opening the page needs the whole link (id and
  token). The page sets a one-time nonce in a `__Host-` `SameSite=Lax` cookie and in
  the form; the link reservation needs both, compared with `subtle`. A forged
  cross-site `POST` reserves nothing (no login CSRF).
- **Link and code attempts are separate**, so link guesses never use up the code.
- **Nobody is locked out cheaply.** Past the code cap an email carries only the link;
  only past the higher mail cap is a request refused (see "Send limits").
- **The secrets come only from a send decision.** `issue` returns an
  `IssuedChallenge`; only `SendLimits::decide(..) == Send(delivery)` gives the code,
  the link and the pending cookie.
- **One refusal.** No slot, wrong browser, wrong or malformed proof, expiry and a
  lost claim all give the same `Verdict::Refused` or "no row".
- **The redeem claim checks the expiry at the time of the batch**, with the clock of
  the database, and a `ConsumeProposal` builds one batch only (it is moved).
- **Sign-out retires** sessions (one, or every session of a principal).
- **Only digests are stored.** Code and link: HMAC-SHA256 with keys that HKDF-SHA256
  derives from one 32-byte master key per app, bound to app, purpose, principal and
  challenge id. Session tokens, the pending token, the link lookup and the confirm
  nonce: SHA-256 of 256-bit random values.
- **`now` must be Unix seconds**; milliseconds are refused (`LATEST_UNIX_SECONDS`).
- No `Debug`, `Display` or serialization on keys, secrets, records, reservations,
  decisions with secrets or SQL values.

## Frozen values

The HKDF salt `passwordless-auth.v1`, the HKDF info strings and the digest domain
tags are **frozen from the first release tag**. A change makes every stored digest
unusable. The test `digests_match_the_known_answers` pins them.

## Use it in a Worker with D1

D1 has no interactive transaction: each statement or `batch` is one atomic unit,
and other requests run between units. The contract is built for that. The `sql`
module has every statement as a constant (numbered parameters `?1`, `?2`, ...) and a
builder that returns it with its parameters in order. A D1 adapter is one function:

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

Integers are Unix seconds, counters, limits and reservation markers, all below 2^53.

1. **Schema.** Put `sql::SCHEMA` in a D1 migration. Tables from an earlier version of
   this crate must be dropped first (`CREATE TABLE IF NOT EXISTS` keeps them, and the
   statements then fail closed).
2. **Keys.** A random 32-byte master key as a Worker secret, one per app. Build
   `ChallengeKeys::new(&master)` per request.
3. **Time.** Every `now` is Unix **seconds**: on a Worker
   `let now = (js_sys::Date::now() / 1000.0).floor() as i64;`
   (in JavaScript `Math.floor(Date.now() / 1000)`). `Date.now()` alone is in
   milliseconds; every builder refuses it with `Error::InvalidPolicy`.
4. **Issue** (`POST` of the email form). Refuse unless
   `request_is_same_origin(sec_fetch_site, origin, own_origin)`. Normalize the
   address (trim, lowercase) and the client (`CF-Connecting-IP`, or its IPv6 /64).
   `let new = issue(&keys, ChallengePolicy::default(), app, principal, purpose, now)?;`
   then run `db.batch(sql::issue(new.record(), &SendSubject { limits, address_digest,
   client_digest }, previous_pending))` with `keys.limit_subject(app, "address", addr)`
   and `keys.limit_subject(app, "client", client)`; `previous_pending` is
   `session_digest` of the `PENDING_COOKIE` that the browser sent, if any. Read the
   `with_code` column of the rows of result 0 and call
   `limits.decide(new, Ok(&with_code))` (or `Err(e)` if the batch failed).
5. **Send.** On `SendDecision::Send(delivery)`: set `delivery.pending_cookie()` as
   `Set-Cookie`, and email the link `/sign-in/link?id=<identifier>&token=<link>` and,
   when `delivery.secrets().code()` is `Some`, the code. A link-only email says "use
   the link". On `Refuse`: send nothing. Show the same neutral message either way.
   Never log the code, link or token.
6. **Code** (`POST`, same browser only). Same-origin check. `let reserve =
   sql::reserve_code(app, purpose, &session_digest(pending_cookie), code, now)?;` Run
   `reserve.statement()` as ONE statement. No row: refuse. One row: build a
   `ReservedRow` from its columns, then `evaluate(&keys, reserve.reserved(row)?,
   now)` with a clock read after the statement returned. `Proven(p)`: step 9.
   A SQLite host must not run the reservation inside a transaction that it may roll
   back: a rollback would give the attempt back (D1 cannot do this).
7. **Confirm page** (`GET /sign-in/link?id=…&token=…`). `let page =
   sql::open_confirm(app, purpose, id, token, now)?;` Run `page.statement()` as ONE
   statement. No row: the neutral page (below). One row: render the page with its
   `principal`, put `page.nonce()` in the hidden field `nonce`, and send
   `page.set_cookie()`. Never sign in on a `GET`.
8. **Confirm `POST`.** Same-origin check. `let confirmation =
   sql::LinkConfirmation::new(id, token, posted_principal, confirm_cookie_or_empty,
   posted_nonce);` then `sql::reserve_link(app, purpose, &confirmation, now)?` and the
   same steps as in 6. Send `clear_cookie(CONFIRM_COOKIE)`.
9. **Redeem**, at once. Make a session token and CSRF state (32 random bytes each).
   `let batch = sql::redeem(proposal, &SessionRotation { .. });` and run
   `db.batch(batch.statements())` as **one** batch. Success only if the batch did not
   fail and result 0 has one row. Then set the session cookie and clear the pending
   cookie. A batch that runs after the expiry (a retry or a queue) is refused.
10. **Signed-in check.** `sql::select_signed_in_session(app, &session_digest(token),
    now)`; compare the posted CSRF state with `csrf_matches(&stored, &posted)`.
11. **Sign-out** (`POST`, same-origin and CSRF checks). Run
    `sql::retire_session(app, &session_digest(token))`, or for "sign out everywhere"
    `sql::retire_principal_sessions(app, principal)` with the principal of the
    signed-in session. Clear the cookie. Never `DELETE` a session: its foreign key
    refuses it, and housekeeping deletes retired rows in the right order.
12. **Housekeeping.** `db.batch(sql::prune(now)?)` from a cron trigger.

Every refusal of steps 6 to 9 shows one neutral message, for example "This code or
link does not work. Check it, or ask for a new one." Do not tell the user how many
attempts are left.

`examples/passwordless-sqlite` runs every statement on real SQLite, as separate units,
as on D1. Its tests model D1 with interleaved requests on the code path and on the
link path (strangers with only the id, cross-site forgers).

## The confirm page

The link must never sign in on a `GET`: mail scanners open links, and an attacker can
send the victim's browser to a page. For the `GET` of step 7 the host renders:

- No row: the same neutral "This link no longer works. Ask for a new one." page,
  status 200, for every cause (used, expired, superseded, attempts used up, wrong
  token).
- Otherwise "Sign in as **<email address>**?" (HTML-escaped), one "Sign in" button
  and "If you did not ask for this, close this page." The button is a
  `<form method="post">` with hidden fields `id`, `token`, `principal` and `nonce`.
  No script submits it.
- Headers on the page and its `POST`: `Referrer-Policy: no-referrer`,
  `Cache-Control: no-store`, `Content-Security-Policy: frame-ancestors 'none'`, and no
  logging of the query string or form body.

Why it stops login CSRF: an attacker can open his own link and learn `id`, `token`,
`principal` and his nonce, but a cross-site `POST` from the victim's browser carries no
`SameSite=Lax` cookie, so `reserve_link` binds a value that never matches. If he first
sends her browser to the page, her cookie holds a new nonce that he cannot read. Only
the newest confirm page of a link works; an older one is refused.

## Send limits and bounds

`SendLimits::default()`: per address **and** client 3 an hour and 10 a day; per client
10 an hour and 50 a day; **10 emails with a code per address and per principal a
day**; **50 emails per address a day**. All windows slide; one guarded `INSERT`
applies them all, as step 1 of the issue batch. Past the code cap the email carries
only the link; past the mail cap the request is refused.

| Bound (defaults, per day) | Value |
| --- | --- |
| Compared code guesses per address | ≤ 10 × 5 = 50, chance ≤ 5 × 10⁻⁵ (about 1.8 % a year under constant attack) |
| Compared code guesses per principal, whatever its addresses | ≤ 50 (the code cap counts the principal too) |
| Emails per address | ≤ 50, of which ≤ 10 with a code |
| Emails per client | ≤ 50 |
| Across many addresses, K clients | ≤ 250 · K guesses: with K = 65 536 (an IPv6 /48 split into /64s) about 16 takeovers a day over ≥ 330 000 addresses; each victim gets the emails |

Remaining risk: about 50 requests from 5 or more clients block new emails to one
address for up to a day. Each of those emails holds a link that works for its owner
for 10 minutes. Choose the client identifier with care: a wider prefix lowers K.

## Threat notes

- **Stolen code.** Useless without the asking browser's pending cookie.
- **Stolen link.** A 10-minute, single-use bearer credential after the confirm click.
  The id alone opens nothing and uses no attempt of the code.
- **Database leak.** Proof digests are keyed. Session, pending, lookup and nonce
  digests are SHA-256 of 256-bit random values.
- **Session fixation.** Sign-in always makes a new token.
- **Timing.** The proof comparison is constant-time. A proven proof runs the redeem
  batch and a wrong one does not, so the time can show a right proof only when the
  sign-in succeeded or the challenge was already used up.
- **Forged reservation.** The marker of a reservation stops honest mistakes (a
  `SELECT` after the `UPDATE`). A host that copies the bound marker into a forged row
  on purpose can get around it; do not do that.
- **Enumeration.** Use one neutral message for every outcome of the send step.

## What the host must do itself

- Generate, store and rotate the master key; one key per app.
- Normalize the address and choose the client identifier.
- Run each statement as one unit and each batch as one D1 `batch` (or one SQLite
  transaction); never split a batch, and never put the reservation and the redeem
  batch in one transaction.
- Use the cookie helpers (`PENDING_COOKIE`, `CONFIRM_COOKIE`, `set_cookie`,
  `clear_cookie`), check `request_is_same_origin` on every form, and check the CSRF
  state of the signed-in session with `csrf_matches`.
- Render the confirm page as described above, and log nothing secret.

## Build, test, size

- `cargo test -p passwordless-auth -p passwordless-sqlite`
- `cargo clippy -p passwordless-auth --lib --target wasm32-unknown-unknown -- -D warnings`
- Wasm size: a smoke module that issues and evaluates one challenge is about 60 KB
  after `wasm-bindgen` (release profile, no `wasm-opt`), measured before ticket 08;
  ticket 05 measures it again.
  The CPU time on a Worker is measured in ticket 05.
