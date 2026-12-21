---
type: Review
title: "Security review 04: passwordless-auth, mail-delivery, passwordless-email, passwordless-sqlite"
description: Independent adversarial review of the sign-in and mail crates against map decisions D2, D3, D7 and the security gate, with reproductions.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:43:56+09:00" }
---

# Security review 04: auth and mail crates

Branch `feat/rust-crates-integration`. The reviewer wrote none of this code. Scope:
`crates/passwordless-auth`, `crates/mail-delivery`, `crates/passwordless-email`,
`examples/passwordless-sqlite`. The Stripe crates are reviewed separately.

Method: I read every source file, ran the existing tests
(`cargo test -p passwordless-auth -p passwordless-sqlite -p passwordless-email -p mail-delivery --all-features`: all pass),
`cargo audit` (no advisory) and `cargo deny check` (advisories, bans, licenses, sources ok).
I wrote temporary tests for the reproductions below, ran them, and deleted them.
The working tree is clean except this file.

## Verdicts

| Crate | Verdict | Reason |
| --- | --- | --- |
| `passwordless-auth` | **Accept after fixes** | H1 defeats the 5-attempt limit of D3 on D1; M1 weakens the browser binding of D3. The crypto, digests, sampling and the redeem batch are correct. |
| `passwordless-sqlite` (example) | **Accept after fixes** | Its reply classes give the oracle of H1, and its tests miss the same-principal binding case (M1). |
| `mail-delivery` | **Accept** | No security defect found. L4 is a hardening item. |
| `passwordless-email` | **Accept** | No defect found. N1 is a design note about the token in the query. |

## Findings

### H1 — Parallel guesses defeat the 5-attempt limit on D1 (High)

- **Where:** `crates/passwordless-auth/src/sql/challenge.rs:31-35` (`RECORD_WRONG_ATTEMPT` is
  guarded by `revision = ?4`); `crates/passwordless-auth/src/evaluate.rs:107-145` (the proof is
  compared before any browser-binding check); `examples/passwordless-sqlite/src/redeem.rs:168-191`
  (`classify_lost_claim` returns `AuthorizationDenied` or `Contended`);
  `crates/passwordless-auth/README.md:85-96` and `:113-115` (the D1 flow reads, evaluates, then writes).
- **What is wrong:** On D1 there is no interactive transaction. The README flow is a `SELECT`,
  then a pure `evaluate`, then a write. A wrong guess is counted only if its revision still
  matches. All parallel requests that read the same revision are evaluated, but only one of
  them is counted; the others get "no row" and are not counted. The author says that these
  losers "reveal nothing". That is false. A **right** guess sent without a valid session
  cookie gives `Proven`, and its claim then fails because there is no binding. The example
  replies `AuthorizationDenied` for that case, and `Contended` (or `InvalidProof`) for a wrong
  guess. A right guess without binding also never counts as an attempt. So the reply
  is an oracle for the code, and parallel requests make it almost free.
- **Attack:** (1) The attacker asks for a code for `victim@example.com` from his own browser.
  He receives a pending session that is bound to that principal, and the challenge id (README
  step 5 keeps it in his session or cookie). (2) He sends many guesses in parallel with no
  session cookie. Each guess that loses the revision race is not counted. The one guess that
  gets `AuthorizationDenied` is the code. (3) He redeems that code with his own pending
  session. He is now signed in as the victim.
- **Reproduction (run):** a temporary integration test on real SQLite followed README steps
  7 to 9 without a transaction. It took 1 000 snapshots at revision 0 (what 1 000 concurrent
  D1 requests see before the first write lands), and submitted 999 wrong codes and the right
  code with no cookie. It used the example's reply rule. Output:
  `guesses=1000 counted=1 attempts_in_db=1 found=true`. Then `redeem_and_rotate` with the
  revealed code and the attacker's pending session returned `Authenticated`.
  The interleaving was set by the test. How many guesses fit in one revision window on a real
  D1 depends on the D1 throughput and on the round-trip time between a request's read and its
  write. I did not measure it on D1. Hundreds of guesses for each counted attempt is a
  realistic order of magnitude. Even when every refusal has the same text, the `Proven` path
  runs a 4-statement batch and the `Invalid` path runs one statement. That timing difference
  is a weaker form of the same oracle.
- **Impact:** The 5-attempt limit of D3 does not bound guesses on the production target. The
  documented bound ("50 guesses in 10⁶ per day") is not true. This can lead to account
  takeover of any address.
- **Fix:** Count every evaluation before it can succeed, without depending on the revision:
  1. Check the browser binding **before** the proof is evaluated. Refuse with no
     evaluation when the binding is missing. Then the binding refusal cannot reveal the code.
  2. Make the attempt a reservation:
     `UPDATE … SET attempts = attempts + 1 WHERE … AND consumed_at IS NULL AND expires_at > ?
     AND attempts < attempt_limit RETURNING code_digest, link_digest, attempts, revision`, then
     evaluate on the returned row. Each parallel request must win its own slot, so at most
     `attempt_limit` proofs are ever compared. Then claim with the revision that the reservation
     returned. With this change the limit counts presented proofs, not only wrong ones;
     document that.
  3. Give one identical reply for every failure (`InvalidProof`, `Contended`,
     `AuthorizationDenied`, `Refused`), and remove the distinction in the example's
     `RedeemOutcome` and in `classify_lost_claim`, or mark it as "logs only".
  4. Add a D1-style test: N parallel wrong guesses and one right guess without a cookie must
     give `attempts == min(N + 1, limit)` and no distinguishable reply.

### M1 — The browser binding is per principal, not per challenge (Medium)

- **Where:** `crates/passwordless-auth/src/sql/challenge.rs:44-53` (the `EXISTS` in
  `CONSUME_CHALLENGE` accepts any live, authorized session of the same app and principal);
  `crates/passwordless-auth/README.md:32-34` and `:118`; test
  `examples/passwordless-sqlite/src/tests/defaults.rs:114-141`, which only tries a session of
  **another** principal.
- **What is wrong:** D3 says "bound to the browser that asked". The claim checks only that
  the presented session belongs to the same principal. It does not check that this session
  asked for this challenge. Anybody can make a pending session for any principal: he asks
  for a code for that address. Pending sessions are not retired when a newer challenge
  supersedes the older one. They must also be long-lived (see L1).
- **Reproduction (run):** temporary test. The attacker asks once for `victim@example.com`
  and keeps his pending cookie (30 days). Later the victim asks from her own browser, and
  her challenge supersedes the attacker's challenge. The attacker uses the victim's link
  (`id` + `token`) with **his** cookie: `redeem_and_rotate` returns `Authenticated`.
- **Impact:** A leaked link, or a code with its id, is a bearer credential for every browser
  that ever asked for that address. Leaks can come from forwarded mail, mail-scanner logs,
  request logs (N1) or a shared mailbox. The README claims "Stolen code. It is useless
  without the asking browser's pending session" and "Another browser gets
  `AuthorizationDenied`". These claims are not true.
- **Fix:** Store the digest of the asking session's token in the challenge row (for example
  `session_digest`, written by `sql::issue`). The claim must require
  `s.token_digest = passwordless_challenges.session_digest`. Also retire the older pending
  sessions of the principal when a new challenge supersedes them, or bind them only to their
  own challenge. Add a test with two browsers of the **same** principal.

### L1 — The signed-in session cannot outlive the pending session (Low)

- **Where:** `crates/passwordless-auth/src/sql/challenge.rs:62` (`min(?6, s.expires_at)`);
  the author noted it in ticket 03.
- **What is wrong:** A pending session is made before any proof. Its natural lifetime is the
  challenge lifetime (10 minutes). But the signed-in session is capped by it.
- **Reproduction (run):** the test made a pending session with 600 s and redeemed it with a
  requested expiry of 30 days. The signed-in session expires after 600 s.
- **Impact:** A host must choose one of two bad options. It can give users 10-minute
  sessions. Or it can give unauthenticated pending sessions the full session lifetime, which
  makes M1 worse and fills the table (L3). Neither option is in the README.
- **Fix:** Cap the new session only by the requested expiry (or by a crate maximum), and do
  not cap it by the pending session. Keep the pending session short (the challenge lifetime).
  State the rule in the README.

### L2 — An attacker can lock any address out of sign-in for a day (Low)

- **Where:** `crates/passwordless-auth/src/sql/sends.rs:14-23`,
  `crates/passwordless-auth/src/limits.rs:101-111`,
  `crates/passwordless-auth/src/sql/challenge.rs:8-10` (supersede).
- **What is wrong (reasoned, not run):** The address limit (3 per hour, 10 per day) is global
  across clients. One client may cause 50 sends per day, so 10 requests for one address use
  that address's daily limit. Each request also supersedes the victim's pending code.
- **Impact:** Denial of sign-in for a chosen user for 24 hours. With the defaults, one IP can
  do this to 5 users per day. An attacker with more IPs can do it to more users. The README
  does not mention it.
- **Fix:** Document the trade-off. Consider a per-(address, client) limit beside the global
  address limit, so that the victim's own client keeps a small budget. Also consider not
  superseding a challenge that a different client issued less than one minute before.

### L3 — Browser sessions are never pruned (Low)

- **Where:** `crates/passwordless-auth/src/sql/sends.rs:25-30` and `:57-65`.
- **What is wrong (reasoned):** `prune` deletes only challenges and sends. A
  `browser_sessions` row is made by every unauthenticated "send me a code" request, and no
  statement deletes it after it expires or is retired.
- **Impact:** The table grows without limit. Unauthenticated clients can make it grow, up to
  the send limits for each IP. With L1, these rows also stay valid for a long time.
- **Fix:** Add `DELETE FROM browser_sessions WHERE expires_at < ?1 OR retired_at < ?1` to
  `prune`. Keep the `authentication_causes` foreign key in mind: delete its rows first, or use
  `ON DELETE CASCADE`.

### L4 — The mail selection has no production guard (Low)

- **Where:** `crates/mail-delivery/src/transport.rs:40-60`.
- **What is wrong (run):** A probe test gave these results. When the token is unset or blank
  (`"   "`) and `MAILPIT_URL` is set, `from_vars` returns `Mailpit(...)` with no error. The
  loopback rule blocks a remote sink. It does not block a Mailpit on the same network
  namespace, for example Docker `network_mode: host` or a sidecar on Dokploy. On a Worker,
  every send then fails as `Unknown { Network }` and not as "not configured".
- **Impact:** If a production deployment forgets the secret but keeps a development
  variable (for example wrangler `[vars]`), production sign-in mail goes to a sink and is
  reported as `Accepted`, or it fails with a misleading reason. This does not leak the token.
- **Fix:** Make Mailpit opt-in with a second explicit flag (for example `MAIL_DEV=1`), or let
  the host pass an environment value, and refuse Mailpit when the environment is production.
  Treat a token variable that is present but blank as an error, not as unset.

### N1 — The link token is in the query string (Note)

- **Where:** `crates/passwordless-auth/README.md:83`
  (`/sign-in/link?id=<identifier>&token=<link>`); `crates/passwordless-email/src/lib.rs:91`
  refuses a URL with a fragment.
- **Reasoned:** Workers Logs, Logpush and proxies record the full URL. The HTML email sets
  `<meta name="referrer" content="no-referrer">`, but that tag protects only the email
  client. The confirm page must also send `Referrer-Policy: no-referrer`. With M1 fixed, a
  logged link is useless. Without that fix, it signs in any browser that ever asked for the
  address.
- **Suggestion:** Fix M1. On the confirm page, set `Referrer-Policy: no-referrer` and
  `Cache-Control: no-store`, and turn off URL logging for that route. You can also allow a
  fragment (`#token=`) in `passwordless-email`, so that a host can choose to keep the token
  out of server logs.

### N2 — Login CSRF and integration hazards (Note)

- **Reasoned:** The "send me a code" form has no session, so the session CSRF state cannot
  protect it. A cross-site `POST` can give the victim's browser a pending session for the
  attacker's address. Then the victim only has to confirm the attacker's link on the confirm
  page, and she is signed in to the attacker's account. `SameSite=Lax` stops a cross-site
  `POST` to redeem the link, so the victim must click once. The confirm page must show the
  address that will be signed in.
- Nothing makes a host run `record_send` before `sql::issue`. Consider an `issue` that needs
  a `SendDecision::Send` value.
- The README does not say that the host must compare the CSRF state from
  `SELECT_SIGNED_IN_SESSION` in constant time. Add a helper with `subtle`, or a note.

## Checked and found correct

- **Redeem batch, statement by statement.** Step 1 writes `claim_digest`, a fresh random
  digest, only when every guard holds. Steps 2 to 4 select through
  `claim_digest = <new digest>`. When the claim fails, no row has that value, so each of
  them changes 0 rows. A second cause insert fails the primary key and rolls back the whole
  batch. The four statements are safe even if a host runs them as separate statements: step
  1 alone decides, and a failure after step 1 fails closed (consumed, no session). These
  races give exactly one session: code + code, code + link, a replay after success, a stale
  batch, and a replay from another browser. The existing tests cover them, and I confirmed
  them by reading the code.
- **Boundaries.** `attempts < attempt_limit`: 5 wrong proofs, then even the right code is
  refused. Expiry is `now >= expires_at` in `evaluate` and `expires_at > now` in SQL; the
  two agree. A supersede also bumps the revision.
- **Crypto.** HKDF-SHA256 with a fixed salt and separate info strings for code, link and
  limit keys. HMAC input is a domain tag, then length-prefixed app, purpose, principal and
  id, then the secret. `subtle::ct_eq` compares the 32-byte digests. Session tokens are
  256-bit random values, and only their SHA-256 is stored. The code sampling rejects values
  at or above 4 294 000 000, so there is no modulo bias, and leading zeros are kept. The
  randomness is `getrandom` (`crypto.getRandomValues` on wasm32-unknown-unknown). There is no
  hand-written crypto.
- **Secrets in output.** `ChallengeKeys`, `DeliverySecrets`, `ChallengeRecord`, `Value`,
  `Statement`, `Transition`, `SessionBearer`, `Message`, `PreparedRequest` and `Email` have
  no `Debug` or `Display`. The `Debug` of `SendKey` prints `<redacted>`. No error variant
  carries input. `unsafe_code = "forbid"` is set for the whole workspace, and no `unsafe`
  is used.
- **mail-delivery endpoint parser.** It refuses all of these (run): user info, `@` and `#`
  tricks, uppercase scheme or host, trailing dots (`localhost.`, `127.0.0.1.`),
  `[::ffff:127.0.0.1]`, `[0:…:1]`, `127.1`, `0x7f000001`, a backslash, percent escapes, a
  query, ports `0`, `65536` and empty, leading space, CRLF, a Cyrillic homoglyph, and
  `localhost.evil.com`. Mailpit accepts only `127.0.0.1`, `[::1]` and `localhost`. The token
  charset excludes CR and LF, so header injection is not possible. Bodies are built with
  serde, so JSON injection is not possible. The native client does not follow redirects or
  use a proxy. It is HTTPS only unless the endpoint is loopback. The response is bounded by
  `content-length` and by a chunk loop. The Worker README uses `RequestRedirect::Manual`.
- **passwordless-email.** The link must be HTTPS with the exact origin of the configured
  origin, so a look-alike host, another port or an IDN host is refused (run). User info and
  fragments are refused. The brand, code and link are HTML-escaped (`<`, `>`, `&`, `"`,
  `'`). Control characters (CR, LF, NEL) in the brand and subject are refused (run). The
  email has no image, script or tracking.
- **Dependencies.** `cargo audit`: no advisories in 195 crates. `cargo deny check`: ok.
