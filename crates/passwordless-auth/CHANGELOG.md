---
type: Changelog
title: passwordless-auth changelog
description: Changes of the passwordless-auth crate, newest first.
tags: [rust, auth, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

### Documentation

- In a Cloudflare Worker, the new crate `worker-host` does the connections, so the README points to
  it and not to an adapter to copy. No code change.

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

No change; the version follows the workspace.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

## 0.3.1 — 2026-12-22

No change; the version follows the workspace.

## 0.3.0 — 2026-12-22

### Added

- **A daily limit for a network.** `SendLimits` counts the emails that all clients of
  one network caused in the last 24 hours, in the same guarded insert as the other
  limits. Default 200 (`DEFAULT_NETWORK_MAILS_PER_DAY`), at least 1
  (`SendLimits::with_network_per_day`, `SendLimits::network_per_day`). The refusal is
  the same `SendRefusal::LimitReached`.
- `sql::MIGRATION_0_3`: the migration of a database of 0.1.0 or 0.2.0. It adds the
  column `passwordless_sends.network_digest` (`NULL` in old rows, so they count for no
  network) and the index `passwordless_sends_network`. It keeps every row.

### Changed (breaking)

- `sql::SendSubject` has the new field `network_digest`: the keyed digest of the
  network of the client (`limit_subject(app, "network", ..)`).
- `sql::RECORD_SEND` has 15 parameters (`?14` the network digest, `?15` the network
  limit) and writes `network_digest`. `sql::SCHEMA` has the new column and index; on
  a database of 0.2.0 it fails until `MIGRATION_0_3` ran.

### Documentation

- The confirm page and every answer of the sign-in paths use
  `Referrer-Policy: strict-origin` (was `no-referrer`). With `no-referrer` Chromium
  sends `Origin: null` on a form `POST` (Fetch standard, "append a request `Origin`
  header"), and `request_is_same_origin` refuses it, so no form worked in Chromium.
  `strict-origin` sends only the origin as `Referer`, never the link token.
- "Risks you accept": the network limit can block the sign-in emails of a whole
  network for a day (risk 11); risk 4 now has the bound per network.

### Upgrade from 0.2.0

1. **Migrate first.** Add `sql::MIGRATION_0_3` as a new D1 migration (for example
   `migrations/0002_passwordless_auth_0_3.sql`) and apply it before you deploy the
   Worker of 0.3.0. Never change the SQL of the migration of 0.2.0: D1 does not run it
   again on a deployed database, so a column added there never comes, and on a new
   database `0002` then fails with "duplicate column".
   - **The wrong order, and what it looks like:** a Worker of 0.3.0 on a table without
     the column fails every send in the limiter (D1: "no such column:
     network_digest"), and `decide` gives `SendRefusal::LimiterUnavailable`. A host
     that answers every refusal with "check your email", as the starter of 0.2.0 does,
     then tells every user that an email was sent, sends none, and logs nothing. Step 6
     makes it visible.
   - **The right order:** a Worker of 0.2.0 keeps working on the migrated table. Its
     statement names its columns, so its sends get `network_digest = NULL` and count
     for no network: while old and new Workers both run, the network limit counts
     only the sends of the new one.
2. Give the network in the `SendSubject`: with `rate-limit`,
   `NetworkKey::from_address(cf_connecting_ip)` and
   `network_digest: &keys.limit_subject(app, "network", network.as_str())`. **No
   network** (no trusted client address, for example a native app): pass the client
   digest as `network_digest`. Never a constant: one constant makes the whole app one
   network with 200 emails a day.
3. Optional: `SendLimits::default().with_network_per_day(n)?`.
4. Set `Referrer-Policy: strict-origin` on every answer of the sign-in paths, and the
   same value in a `<meta name="referrer">` if the pages have one.
5. **A copy of the 0.2.0 starter** does not build until you change two things. Add
   `migrations/0002_passwordless_auth_0_3.sql` with a comment and then exactly
   `sql::MIGRATION_0_3` (copy it from `examples/worker-starter` of 0.3.0). In
   `src/store.rs`, replace `MIGRATION` and `MIGRATION_MATCHES_SCHEMA` (the check of
   `0001` against `sql::SCHEMA`) with the check of `0002`:

   ```rust
   const MIGRATION: &str = include_str!("../migrations/0002_passwordless_auth_0_3.sql");
   const MIGRATION_MATCHES_CRATE: () = assert!(ends_with(MIGRATION, sql::MIGRATION_0_3));
   const _: () = MIGRATION_MATCHES_CRATE;
   ```

   In `0001` change only the comment (it says that the build checks it), never its SQL.
6. **Show a failed limiter.** On `SendDecision::Refuse(SendRefusal::LimiterUnavailable)`
   log one line without values (for example `send limit: storage failed`) and answer
   with a 503 page ("Email is unavailable. Try again in a few minutes."). It does not
   depend on the address, so it shows nothing about an account. Keep the neutral
   answer for `SendRefusal::LimitReached`.
7. Old rows have no network, so for 24 hours after the update the network limit counts
   only the new sends.

## 0.2.0 — 2026-12-22

No code change; the same API as 0.1.0.

### Documentation

- README step 5: a link-only email comes from `passwordless_email::render_link_only`;
  the host no longer writes its own text.

## 0.1.0 — 2026-12-22

First release. Supported databases: Cloudflare D1 and SQLite.

The contract is frozen for the first release (README, "Contract status").

### Changed (final review 12, ticket 14)

- **The code policy is given once (L2).** `SendLimits::decide(self, issued, rows)`
  is replaced by `IssuedChallenge::decide(self, rows)`, which takes no limits: the
  `SendLimits` of the `SendSubject` that built the issue batch are the only source
  of the code policy. A second, different value no longer compiles.
- **The confirm `POST` reads only what a browser sends (N1, N2).**
  `LinkConfirmation::from_post` refuses a body with a byte that a urlencoded form
  serializer never sends (a raw `;`, space, CR or LF), a body above
  `MAX_CONFIRM_FORM_BYTES` (4 KiB) and a `Cookie` header above
  `MAX_COOKIE_HEADER_BYTES` (32 KiB). A `Cookie` header with a control byte binds
  no nonce. A crafted `text/plain` body passed as the header binds nothing.
- **The confirm cookie lives as long as its challenge (N5).** `OPEN_CONFIRM` returns
  `principal, expires_at`; `OpenConfirm::set_cookie(expires_at)` sets `Max-Age` to
  the rest of the challenge's life (at most `MAX_CHALLENGE_LIFETIME`), not 10
  minutes.
- **README.** "Risks you accept" after review 12: the code denial lasts as long as
  the attack runs (L1); no limit counts all emails of the app, and the host control
  is a rate limit per client (L1); confirm cookies can fill the cookie jar (N3).
  The send-limit bounds moved to `docs/bounds.md`.
- **Tests.** The four guards that survived the mutations of review 12 are pinned
  (N4); the `compile_fail` doctests name their error codes (`E0382`, `E0599`).

### Changed (security review 10, ticket 12)

- **Codes are rationed (M1).** `SendLimits::default()` allows 3 emails with a code
  per address and per principal a day (was 10) and 1 000 for the whole app an hour
  (`with_app_code_mails_per_hour`, `DEFAULT_APP_CODE_MAILS_PER_HOUR`). New
  `CodePolicy` (`Rationed`, `LinkOnly`) and `with_code_policy`. `RECORD_SEND` has 13
  parameters (`?13` the app ration; `LinkOnly` binds 0 for `?11` and `?13`). New
  index `passwordless_sends_codes`. `decide`: any single row other than `1` sends the
  link only (was a refusal for an unexpected value); more than one row or an error
  still refuses.
- **Sign out everywhere ends open challenges (L1).** `retire_principal_sessions`
  returns `[Statement; 2]` for one batch: `RETIRE_PRINCIPAL_SESSIONS` and the new
  `CONSUME_PRINCIPAL_CHALLENGES`.
- **Lifetimes in seconds with hard maxima (L2, N3).** `SessionRotation::lifetime:
  SessionLifetime` (1 s to `MAX_SESSION_LIFETIME`, 400 days) replaces
  `requested_expires_at`; `INSERT_SIGNED_IN_SESSION` sets the expiry to the database
  clock plus `?6`. `ChallengePolicy::new` refuses a lifetime above
  `MAX_CHALLENGE_LIFETIME` (1 hour).
- **The crate reads the confirm request (L3).** `sql::open_confirm(app, purpose,
  method, query, now)` takes the raw query and opens the page only for `GET`;
  `LinkConfirmation::from_post(method, cookie_header, form_body)` replaces
  `LinkConfirmation::new` and parses the raw `Cookie` header and form body (cookie
  and form nonces are distinct internal types). New `Error::InvalidRequest`;
  `OpenConfirm::identifier`, `OpenConfirm::link_token`,
  `LinkConfirmation::clear_cookie`. `LinkConfirmation` has no lifetime parameter.
- **One confirm cookie per challenge (N5).** `CONFIRM_COOKIE_PREFIX` plus the
  challenge id replaces `CONFIRM_COOKIE`.
- **Documentation.** `decide` states that it trusts its input (N1). README: bounds
  for any 24-hour window and the formula for N accounts (N2, M1), confirm-page
  guidance (button names the address, double-click, mail scanners, logs, clocks;
  L4, N4), "Risks you accept".

### Changed (security review 08, ticket 10)

- **Confirm page bound to its browser (A1).** `sql::open_confirm(app, purpose, id,
  token, now)` replaces `SELECT_LINK_TARGET` / `select_link_target`: one `UPDATE`
  (`OPEN_CONFIRM`) that needs the id and the SHA-256 of the link token, stores the
  digest of a fresh one-time nonce and returns the principal. `reserve_link(app,
  purpose, &LinkConfirmation, now)`: `LinkConfirmation::new` compares the cookie and
  form nonces with `subtle`; `RESERVE_LINK_ATTEMPT` requires `confirm_digest` and
  clears it. A forged cross-site `POST` reserves nothing.
- **No cheap lockout (A2, N3).** `RECORD_SEND` returns `with_code`: past
  `code_mails_per_day` (per address and per principal, default 10) the email carries
  only the link and the challenge has a code limit of 0; past
  `mails_per_address_per_day` (default 50) it is refused. `SendLimits::new` takes six
  limits; `clients_per_address_per_day` is removed. The principal digest is made by
  `issue`.
- **Secrets only from a send decision.** `issue` returns `IssuedChallenge`;
  `SendLimits::decide(issued, Ok(&with_code))` returns `SendDecision::Send(Box<Delivery>)`
  (code, link, pending cookie) or `Refuse`. `DeliverySecrets::code` is an `Option`.
  `sql::issue(record, &SendSubject, previous_pending)` uses the record's issue time.
- **Late redeem (A3).** `CONSUME_CHALLENGE` and the session insert use the clock of
  the database. `sql::redeem(proposal, &rotation)` takes the proposal by value and
  returns `Redeem`; run `Redeem::statements()`. `ConsumeProposal::consumed_at` is gone.
- **Sign-out (A4).** `RETIRE_SESSION`, `RETIRE_PRINCIPAL_SESSIONS` and their builders
  (new `sql::session` module, also home of `select_signed_in_session`).
- **Separate link attempts (N2).** Columns `link_attempts`, `link_attempt_limit`;
  link guesses never use up the code.
- **Time.** Every `now` must be Unix seconds below `LATEST_UNIX_SECONDS` (10^11);
  `sql::prune` returns a `Result`.
- **Schema.** New columns `link_lookup`, `link_attempts`, `link_attempt_limit`,
  `confirm_digest` (challenges) and `principal_digest`, `with_code` (sends), and an
  index; `attempt_limit` may be 0. Drop tables of an earlier version first.

### Added (ticket 10)

- `PENDING_COOKIE`, `CONFIRM_COOKIE` (`__Host-` names), `set_cookie`, `clear_cookie`,
  `request_is_same_origin` (`Sec-Fetch-Site` and `Origin` check of a form),
  `Delivery::pending_cookie`, `ChallengeRecord::issued_at`.
- Tests: one red test per finding (A1–A4, N2, N3), the A5 guard tests, a D1 model of
  the link path, a `compile_fail` doctest for one redemption per proposal.

### Changed (security review 04, ticket 08)

- **Reserve, then compare (H1).** A proof is compared only on a `Reservation`,
  made by `sql::Reserve::reserved` from the row of the guarded
  `RESERVE_CODE_ATTEMPT` or `RESERVE_LINK_ATTEMPT` (`attempts = attempts + 1 …
  attempts < attempt_limit … RETURNING`, with a random marker). `evaluate(keys,
  reservation, now)` consumes it and returns `Verdict::Proven` or one
  `Verdict::Refused`. At most `attempt_limit` proofs are compared per challenge,
  also on D1. Every presented proof uses an attempt, right or wrong.
- **Browser binding per challenge (M1).** `issue` also returns a `PendingSession`;
  the challenge row stores its SHA-256 (`session_digest`). The code reservation finds
  the row by it, so a code works only in the browser that asked. A link works in
  any browser through the confirm page: `reserve_link` needs the principal that
  the page showed (`sql::select_link_target`).
- **Session lifetime (L1).** No pending row in `browser_sessions`; the challenge is
  the pending session. The signed-in session expires when the host asks.
- **Send limits (L2, N2).** The send limit is step 1 of the issue batch
  (`sql::issue(record, &SendSubject, previous_pending, now)`); a refused send
  issues nothing. `SendLimits::new` takes five limits: per address and client
  (3/h, 10/day), per client (10/h, 50/day), different clients per address
  (3/day). Only the same browser's previous challenge is superseded.
- **Housekeeping (L3).** `sql::prune` returns four statements; it also deletes
  expired and retired sessions and their authentication causes.
- The redeem batch has three statements (claim, session, cause) and no revision
  guard; `CONSUME_CHALLENGE` returns `principal, expires_at`.
- Removed: `Transition`, `Refusal`, `Proof`, `ChallengeRecord::restore` and the
  revision, attempts and consumed getters, `sql::SELECT_CHALLENGE`,
  `RECORD_WRONG_ATTEMPT`, `INSERT_BROWSER_SESSION`, `RETIRE_BROWSER_SESSION` and
  their builders, and the standalone `sql::record_send`. A host can no longer
  read digests without reserving.

### Added (ticket 08)

- `session_digest` (SHA-256 of a cookie token) and `csrf_matches` (constant-time
  CSRF check with `subtle`).
- Tests: a D1 model with 1 000 interleaved requests and 24 seeded interleavings;
  contract scans (only a reservation counts an attempt or returns a digest).

### Changed

- Crypto moved from `ring` to RustCrypto (`hkdf`, `hmac`, `sha2`) and `getrandom`.
  The crate builds for `wasm32-unknown-unknown` with no consumer action. For the
  same inputs and the same salt the digests are identical (known-answer test).
- **Output change:** the HKDF salt is now `passwordless-auth.v1` (was a value with a
  product name). Digests made before this change do not verify. No application used
  the crate. The salt is frozen from the first release tag.
- `DEFAULT_ATTEMPTS` is 5 (was 12), per map decision D3.

### Added

- `sql`: the D1 and SQLite storage contract — schema, issue batch, guarded
  wrong-attempt `UPDATE`, the four-statement redeem batch with the browser
  binding, signed-in session lookup, send log, housekeeping.
- `SendLimits`, `SendDecision`, `SendRefusal`: fail-closed limits per address and
  per client, per hour and per day; `ChallengeKeys::limit_subject` for keyed
  digests of the address and the client.
- Tests: five attempts, expiry boundary, unbiased code sampling, limiter failure,
  parameter count of every statement.
