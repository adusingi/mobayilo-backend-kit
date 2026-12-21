---
type: Review
title: "Security review 08: second-round attack on the ticket 08 fixes (passwordless-auth, passwordless-sqlite, mail-delivery selection)"
description: Independent re-check of findings H1, M1, L1, L3 and L4 of review 04 after ticket 08, and a hunt for new problems in the reservation redesign, with reproductions.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:19:14+09:00" }
---

# Security review 08: re-check of the auth fixes

Branch `feat/rust-crates-integration` at `4753242`. The reviewer wrote none of this code and
did not do review 04. Scope: `crates/passwordless-auth`, `examples/passwordless-sqlite`, and
the selection rule of `crates/mail-delivery` (`src/transport.rs`). Target: Cloudflare Workers
with D1. On D1 there are no interactive transactions. One statement or one `batch` is atomic,
and other requests run between them. Integers are bound as JavaScript numbers.

Method: I read every source file in scope, the README files, the CHANGELOG files and ticket 08.
I ran the gates. I copied the workspace to a scratch folder and added temporary tests there
(`recheck.rs` in the example, `recheck_probe.rs` in mail-delivery). I also ran mutations of
the SQL guards. The repository has only this file as a change.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --workspace --all-features` | Pass, 114 tests |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Pass |
| `cargo audit` | Pass (195 crates, no advisory) |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok` |

Toolchain: rustc 1.99.1.

## Verdicts

| Crate | Verdict | Reason |
| --- | --- | --- |
| `passwordless-auth` | **Accept after fixes** | H1, M1, L1 and L3 are fixed. Two new Medium findings: the confirm page does not stop login CSRF (A1), and three requests lock a user out of sign-in for a day (A2). |
| `passwordless-sqlite` (example) | **Accept** | It follows the contract, and its D1 model is honest for the code path. Add the tests for the mutation gaps (A5). |
| `mail-delivery` (selection rule) | **Accept** | L4 is fixed. Each probe input gives the correct result. |

## Status of the first-round findings

| Finding | Status | Evidence |
| --- | --- | --- |
| **H1** parallel guesses | **Fixed** | `RESERVE_CODE_ATTEMPT` (`sql/reserve.rs:14-19`) counts the attempt and returns the digest in one guarded `UPDATE … attempts < attempt_limit … RETURNING`. No other statement returns a digest or changes `attempts` (contract scans in `tests/sql.rs:102-133`). `evaluate` takes the `Reservation` by value (`evaluate.rs:51`). The browser binding is in the `WHERE` clause, so a cookie-less right guess finds no row and is never compared. The old oracle is gone. The author's D1 tests pass. **Mutation (run):** when I removed `attempts < attempt_limit` from the code reservation, 2 tests failed. **Model honesty:** each step of `d1_model.rs` runs exactly one unit: one statement, the pure compare, or one batch through `run_batch` with no branch. The scheduler chooses between units, so the model really interleaves at every unit. The model covers only the code path, and it cannot cover a host that does more than the contract allows (A3, A4, N1). |
| **M1** binding per principal | **Fixed for the code** | `session_digest` is `UNIQUE` (`sql/schema.rs:27`), and the code reservation selects by it. **Mutation (run):** when I replaced `session_digest = ?3` with `?3 IS NOT NULL`, 2 tests failed. An absent, empty, all-zero or random cookie reserves nothing, and the count stays 0 (test R7). The link is by design a bearer credential in any browser after the confirm step. That step does not do what the README says (A1). |
| **L1** session capped by pending session | **Fixed** | `INSERT_SIGNED_IN_SESSION` (`sql/challenge.rs:54-59`) uses `?6`, the requested expiry. The author's L1 test passes. The crate sets no maximum. |
| **L2** lockout | **Partly fixed** | One client can no longer lock an address. Three clients can, with 3 requests in total (A2). |
| **L3** sessions never pruned | **Fixed** | `prune` (`sql/sends.rs:91-99`) deletes the causes first, then sessions that expired or retired more than a day ago. Live rows are kept: the cut-off is `now - 86400`, which matches the 86 400 s windows. The author's L3 test passes. |
| **L4** Mailpit in production | **Fixed** | `transport.rs:59-92`. Probe (run), 14 inputs. Production with `MAILPIT_URL` only gives `MailpitDisabled`. Production with `MAILPIT_ENABLED=true`, also with a token or with `" true "`, gives `MailpitInProduction`. `TRUE`, `1` and `""` give `MailpitSwitch`. A token of `"   "` or `"Zoho-enczapikey "` gives `Credential`. `http://mailpit:8025` and `http://0.0.0.0:8025` give `MailpitUrl`. A token without `EMAIL_FROM` gives `Sender`. See also N5. |
| **N1** link in the query | Documented | README `:153-155` gives `Referrer-Policy`, `no-store` and no logging. |
| **N2** login CSRF, issue order, CSRF compare | **Partly fixed** | The send limit is now step 1 of `sql::issue`, and `csrf_matches` uses `subtle`. Login CSRF is still possible (A1). |

## New findings

### A1 — The confirm page does not stop login CSRF (Medium)

- **Where:** `crates/passwordless-auth/README.md:141-159`; `sql/reserve.rs:97-132`
  (`reserve_link` needs only `id`, `token` and `principal`); README step 8 `:114-117`, which
  sets the session cookie on the response to that `POST`.
- **Reasoning (not run in a browser):** The README says the confirm page prevents login CSRF.
  Every input of the confirm `POST` is known to the attacker. He asks for a link for his own
  address and receives `id` and `token`. A `GET` of the confirm page with that `id` shows him
  `principal`. He puts an auto-submitting `<form method="post">` with these three fields on
  his own site. The victim's browser makes a top-level cross-site `POST` and does not show
  the confirm page. The request needs no cookie: the link path is not bound to the browser
  (I confirmed by running `m1_a_link_in_another_browser_needs_the_confirmed_address` and R5).
  RFC 6265bis lets a response to a top-level navigation set a `SameSite=Lax` or `Strict`
  cookie. So the victim's browser now holds the attacker's session. `frame-ancestors 'none'`
  stops only clickjacking.
- **Impact:** The victim is signed in to the attacker's account. What she then enters (data,
  uploads, payment details) goes to the attacker. The posted principal stops only a confused
  user, and only when the user sees the page.
- **Fix:** Bind the `POST` to the `GET`. The `GET` sets a random nonce in a
  `__Host-…; SameSite=Lax; HttpOnly` cookie and puts the same nonce in the form. The `POST`
  compares them with `csrf_matches` and refuses without a reservation when they differ.
  Because the cookie is `Lax`, a cross-site `POST` cannot carry it. Also refuse a `POST` whose
  `Sec-Fetch-Site` is neither `same-origin` nor `none`, or whose `Origin` is a foreign
  origin. Put this in the contract, for example `reserve_link(…, confirm_nonce_digest)`, so
  that a host cannot leave it out.

### A2 — Three requests lock any user out of sign-in for a day (Medium)

- **Where:** `sql/sends.rs:15-28` (the `count(DISTINCT client_digest) … < ?10` branch),
  `limits.rs:25-27` and `:130-142`, README `:170-172`.
- **Reproduction (run, test R1):** Three clients each ask once for `victim@example.com`. Then
  a new client of the victim gets `LimitReached`, at +60 s and also at +86 000 s. To scale,
  three other attacker clients asked for 50 addresses at 10 an hour. Result:
  `locked_out_addresses_with_3_clients=50`.
- **Impact:** Before ticket 08, a lockout took 10 requests from one client, and one client
  could lock about 5 addresses a day. Now it takes 3 requests from 3 clients (3 IPv6
  addresses are enough), and 3 clients lock 50 addresses a day. In version 1 the email is the
  only way to sign in. The owner's client is exempt only if it asked in the last 24 hours. The
  victim can use a link from the attacker's emails, but only for 10 minutes after the attack.
  The attacker can repeat the attack each day. The author documents this risk, but the
  trade-off is worse than before.
- **Fix:** Do not refuse at the distinct-client cap. Over the cap, issue a challenge that has
  a link only, for example an attempt limit of 0 for the code. A 256-bit link cannot be
  guessed, so the guessing bound stays at 150 a day, and the owner always has a way to sign
  in. Bound the link-only mail with the per (address, client) limits and with a separate
  daily cap per address that is larger. As an alternative, let a browser that has a
  long-lived "known device" cookie from an earlier sign-in skip the cap.

### A3 — A stale `ConsumeProposal` redeems after expiry, and it can be reused (Low)

- **Where:** `sql/challenge.rs:43-47` (`expires_at > ?4`, where `?4` is `proposal.consumed_at`),
  `:163-194` (`redeem` borrows the proposal), `evaluate.rs:11-17`.
- **Reproduction (run, test R3):** The challenge lives 2 s. I evaluated the code at `t`,
  waited 4 s, then ran `sql::redeem`. The result was `late_batch_changes=[1, 1, 1]`, so the
  sign-in succeeded after the expiry. The claim compares the expiry with the time of
  `evaluate`, not with the time of the batch. On D1 a batch cannot read a fresh clock. The
  example checks a fresh clock only because SQLite lets it branch (`redeem.rs:116-118`).
  The same proposal also builds any number of batches. A replay changes nothing
  (`[0, 0, 0]`), so single use holds.
- **Impact:** The window is equal to the host's delay between `evaluate` and the batch, for
  example a retry loop or a queue. Small in practice.
- **Fix:** Make `redeem` take the `ConsumeProposal` by value. Bind a second time parameter:
  the host's clock, read just before the batch. As a simpler option, refuse in `redeem` when
  the proposal is older than a few seconds.

### A4 — The contract has no sign-out, and the obvious `DELETE` fails (Low)

- **Where:** `sql/schema.rs:50` (`authentication_causes.session_id REFERENCES
  browser_sessions(id)`, no `ON DELETE`). No statement sets `retired_at`, but
  `SELECT_SIGNED_IN_SESSION` and `prune` read it.
- **Reproduction (run, test R6):** After a sign-in,
  `DELETE FROM browser_sessions WHERE token_digest = ?` failed on the foreign key
  (`naive_delete_is_err=true`). `select_signed_in_session` still found the session. D1
  enforces foreign keys by default.
- **Impact:** A host writes its own sign-out. If it only clears the cookie or ignores the
  error, the server session stays valid until it expires. Because L1 is fixed, that can be
  30 days or more. A stolen cookie then outlives the sign-out.
- **Fix:** Add `RETIRE_SESSION` (`UPDATE browser_sessions SET retired_at = ?3 WHERE app = ?1
  AND token_digest = ?2 AND retired_at IS NULL`) with a builder, plus a "retire all sessions
  of a principal" statement. Document them in README step 9.

### A5 — The tests do not catch three guard mutations (Low)

- **Reproduction (run):** I ran each mutation alone, then restored the file. These mutations
  made **no test fail**:
  - In `SUPERSEDE_CHALLENGES`, I replaced `session_digest = ?2` with `?2 IS NOT NULL`. Then a
    browser that asks again cancels every open challenge of the app. This brings back the
    cross-browser cancel of L2, and makes it larger.
  - In `CONSUME_CHALLENGE`, I removed `expires_at > ?4`.
  - In `RESERVE_LINK_ATTEMPT`, I removed `expires_at > ?5`.

  The last two are covered by `evaluate` today. The first one is a silent security
  regression.
- **Fix:** Add three tests. (1) Two browsers ask for one address, and then one asks again:
  the other browser's code still works. (2) A redeem batch on an expired row gives 0 rows.
  (3) An expired link reserves nothing and counts no attempt.

### N1 — The marker can be read, so a host can forge a reservation (Note)

- **Reproduction (run, test R4):** `Reserve::statement().params()[4]` is the marker. I bound
  it into a plain `SELECT … ?1 AS reservation`. `reserved` accepted that row, and I compared
  20 guesses with `attempts_in_db=0`.
- **Assessment:** This needs a deliberate bypass. The marker still guards against the honest
  mistake that it was made for: "UPDATE, then SELECT". If a parallel or failed reservation
  changed the marker, that row is refused. I checked collision (2^-53), range (`& (2^53-1)`,
  `random.rs:50-58`, inside `Number.MAX_SAFE_INTEGER`) and reuse across challenges (the
  session digest is unique, and a link reservation checks the id). I found no problem. Say
  in the docs that the marker guards against mistakes only, not against a hostile host.
  Also, a SQLite host that wraps the reservation in its own transaction and rolls it back
  gets the attempt back (README `:201-203` documents this). On D1 this cannot happen.

### N2 — An identifier without its token burns the owner's code (Note)

- **Reproduction (run, test R5):** With only the challenge id, `select_link_target` gave the
  principal. Five `reserve_link` calls with a wrong token used all 5 attempts, and then the
  owner's right code in the owner's browser was refused.
- **Assessment:** The id is only in the email link, so this needs a leak of the link without
  its token. Example: a log that removes `token=` but keeps `id=`. The principal check costs
  the attacker nothing, because the `GET` shows the principal. The SQL `principal = ?` is not
  constant-time, and it does not need to be: the principal is not a secret. Consider separate
  attempt budgets for the code and the link. Then a link-path attacker cannot use up the code
  slots of the browser that asked.

### N3 — The guessing bound, recomputed (Note)

- **Reproduction (run, test R2):** 20 clients asked as often as the limits allow, over 5
  hours: `challenges_in_one_day=30`. That is 3 clients × 10 a day, in a sliding 86 400 s
  window. The author's bound is correct per address: 30 × 5 = 150 comparisons a day, so the
  chance is 1.5 × 10⁻⁴ a day, about 5.3 % a year for one address under constant attack.
- **Two things the README does not say.** (1) The bound is per **address digest**, but a
  challenge is per **principal**. These are two separate inputs (README step 3). If the
  account lookup is looser than the normalization of the limit subject (case-insensitive
  lookup, Gmail dots or `+tag`, secondary emails of one user), each variant gets its own
  30 a day for the same account. Derive the address subject from `record.principal()` inside
  `sql::issue`, or state the rule. (2) Across many addresses the limit is the client budget.
  With an IPv6 /64 as the client, a /48 gives 65 536 clients and about 16 takeovers a day
  over a large user base. Each victim gets the emails. State this population bound.

### N4 — Pending-cookie hygiene and cross-site issue (Note)

- **Reasoning:** The issue `POST` has no CSRF guard. A cross-site `POST` from the victim's
  browser makes a top-level navigation, and its response overwrites her pending cookie. Her
  open code then fails, and she must ask again. It also spends her IP's client budget. If an
  attacker controls a sibling subdomain, he can toss a pending cookie with `Domain=`. The
  README cookie (`Path=/sign-in`) has no `__Host-` prefix. I found no fixation: sign-in always
  makes a fresh token, and the token is returned only on the redeem response. Use
  `__Host-pending` with `Path=/`, and check `Sec-Fetch-Site` on the issue `POST`.

### N5 — mail-delivery: `cfg!(debug_assertions)` as the deployment (Note)

- **Where:** `crates/mail-delivery/README.md:108`. A debug build that is deployed becomes
  `Development`. To get Mailpit, the deployment then also needs `MAILPIT_ENABLED=true` and a
  loopback URL, so two more mistakes. The Worker sample hard-codes `Production`. A developer
  who needs `wrangler dev` will then derive the value from a variable, and that brings back
  the risk of "missing variable means development". Show a sample that fails closed: unknown
  means `Production`.

## Integration steps on D1, followed literally

| Step | Where a reasonable developer can go wrong | Prevented or only documented |
| --- | --- | --- |
| 1 Schema | Applies an old schema from ticket 03: `CREATE TABLE IF NOT EXISTS` keeps it, and the statements then fail. | Fails closed. |
| 3 Issue | Uses `principal` = user id and the raw address for `limit_subject`, while the user lookup is case-insensitive. The guessing bound multiplies (N3). | Only documented ("normalize"). |
| 3 Issue | Sends the email before the batch, or ignores `decide`. `DeliverySecrets` exist before the batch. The challenge is not stored, so there is no auth risk, but the send limit does not stop the mail. | Not prevented. Fix: release `DeliverySecrets` only from a `Send` decision. |
| 3, 6 | Takes "`Date.now()` on a Worker" (README `:204`) literally. That value is in **milliseconds**. The 3 600 s and 86 400 s windows become 3.6 s and 86.4 s, and the lifetime becomes 0.6 s. Sign-in breaks at once, so a developer sees it. A partial "fix" can still break the limits. | Not prevented. Write `Date.now() / 1000`, or reject `now > 10^11`. |
| 4 Cookie | No `__Host-` prefix (N4). | Only documented. |
| 6 Code | An absent cookie handled as `""` or as zeros. | Safe: nothing is reserved (R7). |
| 6 Code | A SQLite host wraps the reservation in a transaction and rolls back on refusal. The attempt is refunded. | Only documented (`:201-203`). Cannot happen on D1. |
| 6 Code | A developer builds `ReservedRow` from a `SELECT` because RETURNING "did not work". | Prevented unless the developer copies the marker (N1). |
| 7 Link | Signs in on the `GET`, or calls `select_link_target` in the `POST` and passes its result as `shown_principal`. The confirm step is then skipped. | Only documented. |
| 7 Link | Builds the confirm page as the README describes. Login CSRF still works (A1). | **Not prevented, and the README is wrong.** |
| 8 Redeem | Checks only "the batch did not throw" and sets the cookie. | Safe: no session row exists without the claim, so the cookie is useless. |
| 8 Redeem | Retries, or queues the batch after `evaluate` (A3). | Not prevented. |
| 9 Signed in | Writes a sign-out with `DELETE`. The foreign key fails, and the session stays valid (A4). | Not covered. |
| 10 Prune | — | Correct. |

## Checked and found correct

- **Redeem batch, 3 statements.** It is all-or-nothing in one D1 batch. When the claim fails,
  steps 2 and 3 select `claim_digest = <fresh digest>` and change 0 rows. I ran a replay with
  a new rotation, and it gave `[0, 0, 0]` with no orphan session (R3). Mutation: when I
  removed the claim filter of step 2, 4 tests failed.
- **Debug and errors.** Only `Error`, `SendLimits`, `SendDecision`, `SendRefusal`,
  `ChallengePolicy` and `StorageError` derive `Debug`, and none of them holds a secret.
  `Reserve`, `Reservation`, `ReservedRow`, `PendingSession`, `ConsumeProposal`, `Statement`
  and `Value` have no `Debug`. `unsafe_code = "forbid"` is set for the workspace.
- **Timing.** "No row" is faster than "row, wrong code", and that is faster than "right code"
  (which adds the batch). Each of these tells the attacker only about his own cookie or
  challenge. A right proof is no longer hidden behind a lost claim.
- **Send-limit race.** `RECORD_SEND` is one `INSERT … SELECT`, so it is atomic on D1. The
  parallel tests pass.
- **Several pending challenges in one browser.** The one cookie points to one challenge.
  "Resend" with the old cookie supersedes the old challenge. The first email's code then
  costs one attempt of the new challenge (R7: `second_attempts_after_first_code=1`). This is
  a usability point, not a security point.
