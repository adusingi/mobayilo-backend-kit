---
type: Guide
title: passwordless-auth
description: Passwordless sign-in for Rust and Cloudflare Workers — a six-digit code and a link token kept only as keyed digests, with the D1 and SQLite storage contract and fail-closed send limits.
tags: [rust, auth, passwordless, cloudflare-workers, d1, sqlite]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:36:42+09:00" }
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
  5 wrong attempts, then even the right code is refused; single use.
- **Two proofs, one challenge.** A 256-bit link token (64 hex characters) is an
  alternative to the code. Using one consumes the challenge for both.
- **Only keyed digests are stored.** HMAC-SHA256 with keys that HKDF-SHA256
  derives from one 32-byte master key per app. Code and link keys differ, so a
  code never verifies as a link. Each digest is bound to the app, purpose,
  principal and challenge id.
- **Constant-time comparison** with `subtle`.
- **Browser binding.** A code or link works only together with the pending
  session that the asking browser holds (an `HttpOnly` cookie). Another browser
  gets `AuthorizationDenied`.
- **Atomic single use.** Every change is one guarded `UPDATE` or one atomic batch.
  Two parallel redemptions (code + code, code + link) create exactly one session.
- **Send limits that fail closed**: per address and per client, per hour and per
  day. A limiter error refuses the request.
- No `Debug`, `Display` or serialization on keys, secrets, records or SQL values.

## Frozen values

The HKDF salt `passwordless-auth.v1`, the HKDF info strings and the digest domain
tags are **frozen from the first release tag**. A change makes every stored digest
unusable. The test `digests_match_the_known_answers` pins them.

## Use it in a Worker with D1

The statements are in the `sql` module, as constants (numbered parameters `?1`,
`?2`, ...) and as functions that return each statement with its parameters in
order. A D1 adapter is one function:

```rust
// Sketch for the `worker` crate; ticket 05 builds the example Worker.
fn prepare(db: &D1Database, statement: &sql::Statement<'_>) -> worker::Result<D1PreparedStatement> {
    let values: Vec<JsValue> = statement.params().iter().map(|value| match *value {
        sql::Value::Null => JsValue::NULL,
        sql::Value::Integer(n) => JsValue::from_f64(n as f64), // Unix seconds, counters
        sql::Value::Text(text) => JsValue::from_str(text),
        sql::Value::Blob(bytes) => js_sys::Uint8Array::from(bytes).into(),
    }).collect();
    db.prepare(statement.sql()).bind(&values)
}
```

1. **Schema.** Put `sql::SCHEMA` in a D1 migration and apply it.
2. **Keys.** Store a random 32-byte master key as a Worker secret (one per app;
   never shared between apps). Build `ChallengeKeys::new(&master)` per request.
3. **Limit the send.** Normalize the address (trim, lowercase) and the client
   (for example the `CF-Connecting-IP` value, or its IPv6 /64). Run
   `sql::record_send(limits, app, &keys.limit_subject(app, "address", addr),
   &keys.limit_subject(app, "client", client), now)`; pass `Ok(meta.changes)`
   or the error to `limits.decide(..)`. On `Refuse`, stop, and show the same
   neutral message as on success.
4. **Pending session (browser binding).** Make 32 random bytes as the token and
   32 as the CSRF state. Run `sql::insert_browser_session(app, principal,
   &sha256(token), &csrf, true, expires_at)`. Set the token in a `Secure;
   HttpOnly; SameSite=Lax` cookie. Store only its SHA-256 digest.
5. **Issue.** `issue(&keys, ChallengePolicy::default(), app, principal, purpose, now)`
   gives the record and the secrets. Run `db.batch(sql::issue(&record, now))`
   (it supersedes the principal's older pending challenges). Keep
   `record.identifier()` in the session or a cookie.
6. **Send** the code and a link (`/sign-in/link?id=<identifier>&token=<link>`) with
   your mail crate. Do not log them; drop `DeliverySecrets` after sending.
7. **Load.** Run `sql::select_challenge(app, purpose, identifier)` and
   `ChallengeRecord::restore(..)`. No row: refuse.
8. **Evaluate.** `evaluate(&keys, &record, app, purpose, identifier, proof, now)`.
   - `Refused(reason)`: refuse; write nothing.
   - `Invalid { expected_revision, .. }`: run
     `sql::record_wrong_attempt(&record, expected_revision, now)`. No row returned:
     another request was first; refuse in the same way.
   - `Proven(proposal)`: go to step 9.
9. **Redeem.** Make a new token and CSRF state. Run
   `db.batch(sql::redeem(&record, &proposal, &SessionRotation { .. }))` as **one**
   batch. The sign-in succeeded only if the batch did not fail and its first
   result has one row. Only then set the new token cookie.
10. **Signed-in check.** `sql::select_signed_in_session(app, &sha256(token), now)`;
    a pending session never matches.
11. **Housekeeping.** Run `sql::prune(now)` from a cron trigger.

The four redeem statements: (1) the claim — `UPDATE … WHERE revision = ?
AND consumed_at IS NULL AND expires_at > ? AND attempts < attempt_limit AND
<browser session valid> … RETURNING principal`; (2) insert the signed-in session;
(3) insert the authentication cause (one per challenge); (4) retire the pending
session. Steps 2–4 select the claim that step 1 wrote (`claim_digest`), so they do
nothing when the claim fails, and the batch needs no branch.

`examples/passwordless-sqlite` runs every statement on real SQLite. Its
`run_batch` emulates a D1 batch, and its tests race redemptions on two connections.

## Threat notes

- **Guessing.** 5 attempts per challenge and the send limits bound the guesses:
  with the defaults, at most 10 challenges per address per day, so 50 guesses in
  10⁶ per day. A request that loses a race is refused and reveals nothing.
- **Database leak.** Digests are keyed: without the master key a leaked row does
  not let anyone test a code. Session rows hold SHA-256 digests of 256-bit tokens.
- **Stolen code.** It is useless without the asking browser's pending session.
- **Session fixation.** Sign-in always makes a new token and retires the old one.
- **Timing.** The proof comparison is constant-time. SQL compares only digests
  and random values.
- **Replay.** A consumed challenge stays consumed; after pruning, the row is gone
  and the redemption finds nothing.
- **Enumeration.** The crate does not decide what the reply says; use one neutral
  message for every outcome of the send step.

## What the host must do itself

- Generate, store and rotate the master key; use a different key per app.
- Normalize the email address and choose the client identifier.
- Run each batch as one D1 `batch` (or one SQLite transaction); never split it.
- Use a correct clock (`Date.now()` on a Worker) for `now`, taken just before the
  statements.
- Set cookies with `Secure`, `HttpOnly`, `SameSite`; check the CSRF state on
  every state-changing form.
- Put the link behind a confirm page with a `POST` (mail scanners open links with
  `GET`), and redeem only on the `POST`.
- Send the email, and log nothing secret: no code, link, token or digest.

## Build, test, size

- `cargo test -p passwordless-auth -p passwordless-sqlite`
- `cargo clippy -p passwordless-auth --lib --target wasm32-unknown-unknown -- -D warnings`
- Wasm size: a smoke module that issues and evaluates one challenge is about 60 KB
  after `wasm-bindgen` (release profile, no `wasm-opt`). The CPU time on a Worker is
  measured in ticket 05.
