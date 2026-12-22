---
type: Guide
title: passwordless-auth
description: Passwordless sign-in for Rust and Cloudflare Workers — a six-digit code and a link token kept only as keyed digests, an attempt reserved before every comparison, a confirm page bound to its browser, the D1 and SQLite storage contract and fail-closed send limits.
tags: [rust, auth, passwordless, cloudflare-workers, d1, sqlite]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:18:03+09:00" }
---

# passwordless-auth

Passwordless sign-in: the user types an email address, gets a six-digit code and a
link, and proves the email with one of them. The crate is pure (no I/O, no database
dependency). It gives the cryptography, the policy and the exact SQL; the host runs
the SQL with its own driver and sends the email.

It builds for `wasm32-unknown-unknown` (Cloudflare Workers) with no feature flag and
no C compiler: the crypto is RustCrypto (`hkdf`, `hmac`, `sha2`, `subtle`), and the
random source is `getrandom`, which uses `crypto.getRandomValues` on that target.

**Contract status.** The schema, the statements and their parameters, and the public
API in this README change only with a note in the CHANGELOG, and a schema change only
with a migration constant for existing databases (0.3.0: `sql::MIGRATION_0_3`). The HKDF salt `passwordless-auth.v1`, the HKDF info strings and the digest domain
tags never change (a change makes every stored digest unusable); the test
`digests_match_the_known_answers` pins them.

## What it guarantees

- **Defaults (map decision D3).** 6-digit code, uniform over `000000`–`999999`
  (rejection sampling, no modulo bias, leading zeros kept); 10-minute lifetime (at
  most 1 hour, `MAX_CHALLENGE_LIFETIME`); 5 attempts for the code and, separately,
  5 for the link; single use.
- **Codes are rationed, links are not.** At most 3 emails with a code per address and
  per principal in any 24 hours, and 1 000 for the whole app in any hour (a host
  setting). Past a ration the email carries only the link, so nobody is locked out
  cheaply; only the higher mail cap refuses. `CodePolicy::LinkOnly` turns codes off.
- **A network has a daily mail limit.** All clients of one network (an IPv6 /48, or
  one IPv4 address) cause at most 200 emails in any 24 hours (a host setting), counted
  in the same guarded insert as the other limits. Past it the request gets the same
  neutral refusal.
- **At most 5 code comparisons per challenge, also on D1.** A proof is compared only
  on a reserved attempt: one guarded `UPDATE … SET attempts = attempts + 1 … WHERE
  attempts < attempt_limit … RETURNING`. No statement takes an attempt back. Every
  presented proof uses a slot, right or wrong.
- **The code works only in the browser that asked** (its pending cookie). A code
  from another browser is never compared.
- **A link works in any browser, only through a confirm page, and only in the
  browser that opened that page.** Opening the page needs the whole link (id and
  token). The page sets a one-time nonce in a `__Host-` `SameSite=Lax` cookie (one
  cookie per challenge) and in the form; the link reservation needs both, compared
  with `subtle`. The crate reads the raw query, form body and `Cookie` header itself,
  and each step checks its method, so a host cannot take the cookie nonce from the
  form or open the page from the `POST`. A forged cross-site `POST` reserves nothing
  (no login CSRF).
- **Link and code attempts are separate**, so link guesses never use up the code.
- **The secrets come only from a send decision.** `issue` returns an
  `IssuedChallenge`; only `new.decide(rows) == Send(delivery)` gives the code, the
  link and the pending cookie. The limits (and the code policy) are given once, in
  the `SendSubject` of the issue batch: an email carries a code exactly when the
  stored challenge compares code guesses.
- **One refusal.** No slot, wrong browser, wrong or malformed proof, expiry and a
  lost claim all give the same `Verdict::Refused` or "no row".
- **The redeem claim checks the expiry at the time of the batch**, with the clock of
  the database, and a `ConsumeProposal` builds one batch only (it is moved).
- **Sign-out retires** sessions. "Sign out everywhere" retires every session of the
  principal and consumes its open challenges in one batch.
- **Sessions end.** The session lifetime is a `SessionLifetime` (1 second to 400
  days); the database adds it to its own clock.
- **Only digests are stored.** Code and link: HMAC-SHA256 with keys that HKDF-SHA256
  derives from one 32-byte master key per app, bound to app, purpose, principal and
  challenge id. Session tokens, the pending token, the link lookup and the confirm
  nonce: SHA-256 of 256-bit random values.
- **`now` must be Unix seconds**; milliseconds are refused (`LATEST_UNIX_SECONDS`).
  No `Debug`, `Display` or serialization on keys, secrets, records, reservations,
  decisions with secrets or SQL values.

## Use it in a Worker with D1

D1 has no interactive transaction: each statement or `batch` is one atomic unit,
and other requests run between units. The contract is built for that. The `sql`
module has every statement as a constant (numbered parameters `?1`, `?2`, ...) and a
builder that returns it with its parameters in order. A D1 adapter is one function:

```rust
// The `worker` crate; examples/worker-starter/src/store.rs is the full adapter.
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

Integers (Unix seconds, counters, limits, markers, lifetimes) are all below 2^53.
D1 returns a BLOB column as an array of numbers; a `Vec<u8>` field read with `serde`
(`D1Result::results`) accepts it.

1. **Schema.** A new database: put `sql::SCHEMA` in a D1 migration. A database of
   0.1.0 or 0.2.0: keep its migration as it is and add `sql::MIGRATION_0_3` as the next
   migration; apply it before the Worker of 0.3.0 serves requests (`SCHEMA` on an old
   table fails, and the send statement then fails closed). The migration keeps every
   row; old sends count for no network. After the migrations a host may run `PRAGMA optimize` (the D1
   documentation advises it after a new index); the send statement does not need the
   statistics: each of its counts has its own index also without them.
2. **Keys.** A random 32-byte master key as a Worker secret, one per app. Build
   `ChallengeKeys::new(&master)` per request.
3. **Time.** Every `now` is Unix **seconds**: on a Worker
   `let now = (js_sys::Date::now() / 1000.0).floor() as i64;`
   (in JavaScript `Math.floor(Date.now() / 1000)`). `Date.now()` alone is in
   milliseconds; every builder refuses it with `Error::InvalidPolicy`.
4. **Issue** (`POST` of the email form). Refuse unless
   `request_is_same_origin(sec_fetch_site, origin, own_origin)`. Normalize the
   address (trim, lowercase) and the client (`CF-Connecting-IP`, or its IPv6 /64), and
   take the network of the client (its IPv6 /48, or the IPv4 address): with
   `rate-limit`, `ClientKey::from_address` and `NetworkKey::from_address`.
   `let new = issue(&keys, ChallengePolicy::default(), app, principal, purpose, now)?;`
   then run `db.batch(sql::issue(new.record(), &SendSubject { limits, address_digest,
   client_digest, network_digest }, previous_pending))`, with
   `limits = SendLimits::default()` (or `.with_app_code_mails_per_hour(n)?`,
   `.with_network_per_day(n)?`, `.with_code_policy(CodePolicy::LinkOnly)`),
   `keys.limit_subject(app, "address", addr)`, `keys.limit_subject(app, "client",
   client)`, `keys.limit_subject(app, "network", network)`, and `previous_pending` =
   `session_digest` of the browser's
   `PENDING_COOKIE`, if any. Pass the `with_code` column of the rows of result 0 to
   `new.decide(Ok(&with_code))` (or `Err(e)` if the batch failed).
5. **Send.** On `SendDecision::Send(delivery)`: set `delivery.pending_cookie()` as
   `Set-Cookie`, and email the link `/sign-in/link?id=<identifier>&token=<link>` and,
   when `delivery.secrets().code()` is `Some`, the code. A link-only email says "use
   the link". `passwordless-email` renders both: `render` with a code and
   `render_link_only` without one (as `examples/worker-starter/src/mail.rs` does). On `Refuse`: send nothing. Show the same neutral message either way.
   Never log the code, link or token.
6. **Code** (`POST`, same browser only). Same-origin check. `let reserve =
   sql::reserve_code(app, purpose, &session_digest(pending_cookie), code, now)?;` Run
   `reserve.statement()` as ONE statement. No row: refuse. One row: build a
   `ReservedRow` from its columns, then `evaluate(&keys, reserve.reserved(row)?,
   now)` with a clock read after the statement returned. `Proven(p)`: step 9.
   A SQLite host must not run the reservation inside a transaction that it may roll
   back: a rollback would give the attempt back (D1 cannot do this).
7. **Confirm page** (`GET /sign-in/link?id=…&token=…`). `let page =
   sql::open_confirm(app, purpose, method, raw_query, now)?;` with the real
   method and the raw query string. With the `worker` crate the real method is
   `req.inner().method()`: `req.method()` turns an unknown method into `GET`. An
   error or no row: the neutral page ("The confirm page").
   Run `page.statement()` as ONE statement. One row: render the page with its
   `principal`, and the hidden fields `id` = `page.identifier()`, `token` =
   `page.link_token()`, `principal`, `nonce` = `page.nonce()`; send
   `page.set_cookie(expires_at)` with the row's `expires_at` (the cookie lives as
   long as the challenge). Never sign in on a `GET`.
8. **Confirm `POST`.** Same-origin check. Refuse a `Content-Length` above
   `MAX_CONFIRM_FORM_BYTES` (4 KiB) before you read the body. Read the body as text
   (`req.text()`, not a parsed form) and pass it with the raw `Cookie` header: `let confirmation =
   sql::LinkConfirmation::from_post(method, cookie_header, &body)?;` then
   `sql::reserve_link(app, purpose, &confirmation, now)?` and the same steps as in 6.
   Send `confirmation.clear_cookie()`. `open_confirm` refuses a `POST`. `from_post`
   refuses a body that a urlencoded form serializer did not make (a raw `;`, space,
   CR or LF: a `text/plain` form), a larger body, and a `Cookie` header above
   `MAX_COOKIE_HEADER_BYTES` (32 KiB); a header with a control byte binds nothing.
9. **Redeem**, at once. Make a session token and CSRF state (32 random bytes each).
   `let batch = sql::redeem(proposal, &SessionRotation { new_token_digest,
   new_csrf_state, lifetime: SessionLifetime::new(Duration::from_secs(30 * 86_400))? });`
   and run `db.batch(batch.statements())` as **one** batch. Success only if the batch
   did not fail and result 0 has one row. Then set the session cookie (result 1 holds
   `expires_at`) and clear the pending cookie. A batch that runs after the expiry (a
   retry or a queue) is refused.
10. **Signed-in check.** `sql::select_signed_in_session(app, &session_digest(token),
    now)`; compare the posted CSRF state with `csrf_matches(&stored, &posted)`.
11. **Sign-out** (`POST`, same-origin and CSRF checks). Run
    `sql::retire_session(app, &session_digest(token))`, or for "sign out everywhere"
    `db.batch(sql::retire_principal_sessions(app, principal))` (one batch: it also
    consumes the open challenges) with the principal of the signed-in session. Clear
    the cookie. Never `DELETE` a session: its foreign key refuses it, and
    housekeeping deletes retired rows in the right order.
12. **Housekeeping.** `db.batch(sql::prune(now)?)` from a cron trigger.

Every refusal of steps 6 to 9 shows one neutral message, for example "This code or
link does not work. Check it, or ask for a new one." Never show attempts left.

`examples/passwordless-sqlite` runs every statement on real SQLite as separate units,
as on D1, with interleaved requests on the code and link paths.

## The confirm page

The link never signs in on a `GET`: it opens a confirm page whose button posts a form
with a one-time nonce. How to render it (the neutral page, the disabled button, the
headers, `Referrer-Policy: strict-origin` on every answer of the sign-in paths, logs,
mail scanners) and why it stops login CSRF: [docs/confirm-page.md](docs/confirm-page.md).

## Send limits and bounds

`SendLimits::default()`: per address **and** client 3 an hour and 10 a day; per client
10 an hour and 50 a day; **200 a day per network** (all its clients together); **R = 3 emails with a code per address and per principal a
day**; **C = 1 000 emails with a code per hour for the whole app**; **50 emails per
address a day**. With the defaults an attacker of any size takes over at most about
0.12 accounts a day on average; with `CodePolicy::LinkOnly`, none. The windows, the
bounds in any 24-hour window and the worked examples are in
[docs/bounds.md](docs/bounds.md).

## Threat notes

- **Stolen code.** Useless without the asking browser's pending cookie.
- **Stolen link.** A 10-minute, single-use bearer credential after the confirm click.
  The id alone opens nothing and uses no attempt of the code. "Sign out everywhere"
  ends it.
- **Database leak.** Proof digests are keyed. Session, pending, lookup and nonce
  digests are SHA-256 of 256-bit random values.
- **Session fixation.** Sign-in always makes a new token.
- **Timing.** The proof comparison is constant-time. A proven proof runs the redeem
  batch and a wrong one does not, so the time can show a right proof only when the
  sign-in succeeded or the challenge was already used up.
- **Enumeration.** Use one neutral message for every outcome of the send step.

## What the host must do itself

- Generate, store and rotate the master key; one key per app.
- Normalize the address and choose the client identifier.
- Run each statement as one unit and each batch as one D1 `batch` (or one SQLite
  transaction); never split a batch, and never put the reservation and the redeem
  batch in one transaction.
- Use the cookie helpers (`Delivery::pending_cookie`, `OpenConfirm::set_cookie`,
  `LinkConfirmation::clear_cookie`, `clear_cookie(PENDING_COOKIE)`), pass the real
  method and the raw query, body and `Cookie` header to the confirm steps, check
  `request_is_same_origin` on every form, and check the CSRF state of the signed-in
  session with `csrf_matches`.
- Render the confirm page as [docs/confirm-page.md](docs/confirm-page.md) describes, and
  log nothing secret.
- Rate-limit the sign-in route per client in front of the Worker; no limit of the
  crate counts all emails of the app (risk 4).
- Give the real network of the client (`NetworkKey` of the trusted address). A wrong
  header makes every request one network, `network:unknown`, with 200 emails a day for
  the whole app.

## Risks you accept

These risks remain after the final review (review 12) and its fixes.

1. **A code can be guessed.** With the defaults an attacker of any size takes over at
   most about 0.12 accounts a day on average (see the bounds). Use
   `CodePolicy::LinkOnly` if that is too much.
2. **An attack turns codes off for everyone, for as long as it runs.** About 1 000
   code mails in an hour use the app ration (about 100 clients and 334 addresses, in
   at least 5 networks); about 480 clients and 8 000 addresses a day, in at least 120
   networks, keep it used up. Since 0.3.0 one network (an IPv6 /48, or one IPv4
   address) causes at most 200 emails a day, so the attack needs 120 networks a day,
   not one /48 with its 65 536 clients. A sign-up form gives the addresses for free. Meanwhile every
   user gets a link-only email. The link still signs them in, but users whose mail
   scanner submits the confirm form cannot sign in until the attack stops.
3. **Mail bombing and lockout.** About 50 requests from 5 or more clients block new
   emails to one address for a day, and K clients block K addresses a day. Each of
   those emails holds a working link for its owner.
4. **No limit counts all emails of the app.** Each client may cause 50 emails a day and
   each network 200, so K networks cause up to 200 · K emails a day (one /48: 200, was
   3.3 million before 0.3.0; one IPv4 address: 50, its client limit binds first). The
   application pays for them in its mail bill and its sender reputation. Put a rate
   limit per client in front of the sign-in route (for example a Cloudflare rate
   limiting rule per IP and per IPv6 /48).
5. **A link is a bearer credential** until it expires, after one click on the confirm
   page, in any browser. Logs, mail scanners and forwarding expose it. A user who
   presses "Sign in" on a page for an address that is not theirs, by a trick or by
   mistake, is signed in to that account.
6. **The host must do its part.** The crate cannot check that the host renders the
   confirm page as described, sends its headers, passes the real method and raw
   request parts, checks the origin of forms and logs no secret.
7. **The send decision trusts its input.** `IssuedChallenge::decide` believes the rows that
   the host passes. A host that skips the issue batch mails without limit (the
   secrets then cannot sign in).
8. **The reservation marker stops mistakes, not forgery.** A host that copies the
   bound marker into a forged row gets around it. A SQLite host that rolls back a
   reservation gets the attempt back (D1 cannot).
9. **Clocks differ** by a few seconds between the Worker and the database at the
   edges of an expiry.
10. **Confirm cookies fill the cookie jar.** Each opened link sets its own confirm
    cookie for the life of its challenge. An attacker who sends a victim's browser
    to many of his links (about 18 clients for 180 links an hour) can fill the jar
    of the site: the browser drops old cookies, or the `Cookie` header grows past
    `MAX_COOKIE_HEADER_BYTES` and the confirm `POST` is refused. Either can sign the
    victim out or stop the sign-in until those challenges end.

11. **An attacker with four /64 clients of one /48 can stop the sign-in emails of that
    whole /48 for a day.** One client cannot: it sends at most 50 a day. With the
    defaults (10 an hour and 50 a day per client, 200 a day per network) an attacker
    with 4 /64 clients of one /48 uses the 200 emails in 5 hours, and with 20 of them
    in one hour (20 · 10). Then every other user of that /48 gets no sign-in email
    until the oldest of those sends is 24 hours old, and 200 sends a day keep it so.
    Where a provider gives each customer a /48 or /56, the attacker blocks only its own
    network; where many customers share one /48 (some mobile and home providers give
    each customer only a /64), it blocks all of them. One IPv4 address cannot do it:
    its client limit (50) binds before the network limit. The refusal is the same
    neutral reply as for every limit, so it does not say which limit refused, and
    shows no address. It shows one number: a client of the network that sends until
    it is refused learns how many sign-in emails the network caused in the last 24
    hours, but only when that count is 150 to 200 (one client sends at most 50 a day;
    k clients learn any count of at least 200 − 50 · k). A host with users on shared
    /48 networks sets `with_network_per_day` higher.

## Build, test, size

- `cargo test -p passwordless-auth -p passwordless-sqlite`
- `cargo clippy -p passwordless-auth --lib --target wasm32-unknown-unknown -- -D warnings`
- Measured in `examples/worker-starter` (2026-12-22, local): the crate adds 44 KB raw,
  16 KB gzip to a Worker's Wasm. The crate work of one sign-in route (with the email
  and the mail request for `POST /sign-in`) is 1.6–12.5 µs as Wasm on V8
  (`examples/sign-in-bench`). A measurement on a deployed Worker is still open.
