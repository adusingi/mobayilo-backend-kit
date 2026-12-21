---
type: Review
title: "Security review 10: third-round attack on the ticket 10 redesign (passwordless-auth, passwordless-sqlite)"
description: Independent re-check of findings A1–A5 of review 08 after ticket 10, focused on the link confirm flow, link-only challenges, the send typestate, the redeem clock and sign-out, with reproductions.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T01:30:00+09:00" }
---

# Security review 10: re-check of the ticket 10 redesign

Branch `feat/rust-crates-integration` at `58ba29c`. The reviewer wrote none of this code and
did not do reviews 04 or 08. Scope: `crates/passwordless-auth` and
`examples/passwordless-sqlite`. Target: Cloudflare Workers with D1 (one statement or one
`batch` is atomic; requests interleave between units; integers bind as JS numbers).

Method: I read every source file in scope, the README, ticket 10 and reviews 04 and 08. I
copied the workspace to the git-ignored `target/scratch/ws` and added one probe file there
(`examples/passwordless-sqlite/src/tests/recheck2.rs`, probes P1–P7). I ran SQL-guard
mutations in that copy and restored each file (the copy of `crates/passwordless-auth` is
byte-equal to the repository afterwards). "Run" means a probe or mutation produced the
output quoted. "Reasoning" means I did not run it.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --workspace --all-features` | Pass, 132 tests, 0 failed |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Pass |
| `cargo audit` | Pass (195 crates, no advisory) |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok` |

Toolchain: rustc 1.99.1.

## Verdicts

| Crate | Verdict | Reason |
| --- | --- | --- |
| `passwordless-auth` | **Accept after fixes** | A1–A5 are fixed in the crate. Fix L1, L2 and L3 (small changes). For M1, add an app-wide guard, or the owner accepts the population bound in writing. |
| `passwordless-sqlite` (example) | **Accept** | It follows the contract. Its tests kill every guard mutation that I tried. |

## Status of the second-round findings

| Finding | Status | Evidence |
| --- | --- | --- |
| **A1** login CSRF on the confirm page | **Fixed** (crate side). See L3 and L4 for what is left. | `OPEN_CONFIRM` (`sql/confirm.rs:20-23`) needs the id **and** `link_lookup`, and stores `H(nonce)`. `LinkConfirmation::new` (`:114-129`) binds `H(cookie_nonce)` only when the cookie is 64 characters and equals the form value under `subtle`; otherwise it binds `NULL`, and `confirm_digest = NULL` is never true. `RESERVE_LINK_ATTEMPT` (`sql/reserve.rs:29-35`) requires `confirm_digest = ?7` and clears it. **Run (P1, honest host):** the attacker's own id, token, principal and nonce, posted without the cookie, are refused. **Run (P2):** challenge X's nonce on challenge Y reserves nothing (`link_attempts_y=0`); a replay of a successful confirm `POST` is refused and counts nothing (`link_attempts_after_replay=1`). **Mutations (run):** removing `confirm_digest = ?7`, not clearing it, removing `link_lookup = ?6` or removing the link-attempt guard of `OPEN_CONFIRM` each fail 1 test. **Reasoning:** the barrier is the secrecy of the nonce, not `SameSite`. The attacker can force a top-level `GET` of his link in the victim's browser, and the response can set the Lax cookie, but the new nonce is random and he cannot read it. He cannot plant a nonce that he knows: only `open_confirm` sets the cookie, `__Host-` stops a sibling or a `Domain=` toss, and `Secure` stops a network attacker. Chrome's two-minute "Lax+POST" exception applies only to cookies without a `SameSite` attribute, so not here. |
| **A2** cheap lockout | **Fixed** | `RECORD_SEND` (`sql/sends.rs:17-34`) computes `with_code` in the same `INSERT`; `INSERT_CHALLENGE` (`sql/challenge.rs:24-30`) stores code limit 0 for a link-only row. `RESERVE_CODE_ATTEMPT` needs `attempts < attempt_limit`, so `0 < 0` never reserves. **Run (P6b):** the host lied and passed `[1]` for a link-only challenge; the right code, from the right browser, was refused with `attempts=0`. The link path of a link-only challenge needs the whole link to open the page and the page's nonce to reserve, so forcing a victim into link-only mail gives the attacker nothing to guess. Lockout now needs 50 mails from ≥ 5 clients; see M1 for the scale. |
| **A3** late redeem | **Fixed** | `CONSUME_CHALLENGE` and `INSERT_SIGNED_IN_SESSION` use `CAST(strftime('%s','now') AS INTEGER)` (`sql/mod.rs:46-50`); `redeem` takes the `ConsumeProposal` by value (`sql/challenge.rs:204`). The batch selects `claim_digest = <fresh digest>` in steps 2 and 3, so a failed claim changes nothing. **Mutation (run):** removing the expiry from the claim fails 2 tests. **Run (P5), the seconds check:** `-1` refused; `0` and `99 999 999 999` accepted; `100 000 000 000`, `1 797 000 000 000` (today in ms) and `i64::MAX` refused, the same for `issue`, `open_confirm`, `reserve_code` and `prune`. Two inputs escape the check (L2, N3). |
| **A4** sign-out | **Fixed**, with L1 | `RETIRE_SESSION` and `RETIRE_PRINCIPAL_SESSIONS` (`sql/session.rs:16-28`); `SELECT_SIGNED_IN_SESSION` needs `retired_at IS NULL`. **Mutation (run):** dropping `principal = ?2` from "sign out everywhere" fails 1 test. "Sign out everywhere" leaves open challenges usable (L1). |
| **A5** test gaps | **Fixed** | **Mutations (run):** supersede `session_digest = ?2` → `?2 IS NOT NULL`: 1 failure. Link reservation without expiry: 1 failure. Claim without expiry: 2 failures. Principal code cap removed: 1 failure. Link-only row stores the full code limit: 1 failure. |

## New findings

### M1 — No app-wide ceiling on code guesses: one free IPv6 /48 attacks every account of a mid-size app at the full rate (Medium)

- **Where:** `crates/passwordless-auth/README.md:177-181`; `limits.rs:140-153`;
  `sql/sends.rs:17-34`.
- **Reasoning, with the arithmetic checked:** Per address: 10 code mails × 5 attempts = 50
  compared guesses a day, chance 50 × 10⁻⁶ = 5 × 10⁻⁵ a day, and
  1 − (1 − 5 × 10⁻⁵)³⁶⁵ = 1.81 % a year. Per principal: also ≤ 50 (the cap counts
  `principal_digest`). Per client: 50 mails a day × 5 = 250 guesses. With K = 65 536:
  250 × 65 536 = 16 384 000 guesses, × 10⁻⁶ = **16.4 takeovers a day**. The attacker needs
  50 × 65 536 / 10 = **327 680** addresses (the README says "≥ 330 000"; the minimum is
  slightly lower). The README numbers are right. What they mean:
  - The limits are per address and per client only. Once K ≥ N / 5, an attacker attacks
    **every** one of N accounts at the per-address maximum. Expected takeovers are then
    N / 20 000 a day, or **about 1.8 % of all accounts a year**, while the attack runs.
    One /48 (65 536 /64 clients) covers N ≤ 327 680. A /48 is often free (tunnel brokers),
    and Cloudflare serves proxied sites over IPv6 by default.
  - The cost falls on the app: 10 code mails a day per account (3.3 million a day for
    N = 327 680). The provider bill and the sender reputation suffer, and every victim
    receives 10 unrequested codes a day. The attacker can add 40 link-only mails per
    address (mail cap 50).
  - Lockout scales the same way: a client sends 10 mails to each of 5 addresses, so
    K clients block K addresses a day.
- **Impact:** The "1.8 % a year" figure reads like a per-user worst case. With a cheap K it
  is the rate for the whole user base.
- **Fix:** Add one app-wide guard to the contract. For example, count compared code
  attempts (or code mails) per app per hour in the issue batch. Past a threshold, issue
  link-only challenges for everyone until the rate falls. Also apply a limit per /48 in
  addition to the /64. Or put Turnstile on the issue form. State the population bound as
  "≈ N / 20 000 accounts a day once K ≥ N / 5". If none of this is done, the owner accepts
  the bound in writing.

### L1 — "Sign out everywhere" leaves open challenges usable (Low)

- **Where:** `sql/session.rs:24-28`; README step 11 (`README.md:130-134`).
- **Reproduction (run, P3):** The owner signs in. A second challenge exists whose link an
  attacker holds (a stolen mail). The owner runs `retire_principal_sessions`. The
  attacker then opens the confirm page and posts: a new session is created, and
  `p3_session_after_sign_out_everywhere_live=true`. The same holds for a redeem batch that
  was in flight: if D1 runs it after the retire, its session is live.
- **Impact:** The user presses "sign out everywhere" because of a suspected compromise.
  An attacker with an open code or link (up to 10 minutes old) keeps or regains access.
- **Fix:** Make "sign out everywhere" one batch of two statements: retire the sessions,
  and `UPDATE passwordless_challenges SET consumed_at = <db now> WHERE app = ?1 AND
  principal = ?2 AND consumed_at IS NULL`. A redeem that commits earlier is retired by
  the first statement. A later one loses its claim (`consumed_at IS NULL` fails). Add a
  test.

### L2 — The session expiry is not checked for milliseconds (Low)

- **Where:** `sql/challenge.rs:79-86` (`SessionRotation::requested_expires_at`) and
  `:148-172`; README `:51` ("milliseconds are refused") and `sql/mod.rs:35-37` ("a
  builder refuses milliseconds").
- **Reproduction (run, P4):** `requested_session_expires_at = now_ms + 30 days in ms`.
  The redeem succeeds. The session is still live 100 years later
  (`p4_live_in_100_years=true`), and `prune` in 100 years keeps it
  (`p4_live_after_prune_in_100_years=true`).
- **Impact:** This is a silent failure. Sign-in works, but a stolen session cookie never
  expires. `retire_session` still works. (`select_signed_in_session` also takes any
  `now`, but a value in ms makes every session look expired, so that error is visible.)
- **Fix:** Make `redeem` return `Result` and refuse `requested_expires_at` outside
  `0..LATEST_UNIX_SECONDS`. Better, take a session lifetime (`Duration`) and compute the
  expiry from the database clock in `INSERT_SIGNED_IN_SESSION`. Correct the README claim.

### L3 — The host can neuter the nonce check, and the API makes that easy (Low)

- **Where:** `sql/confirm.rs:114-129`; README step 8 (`README.md:118-122`).
- **Reproduction (run, P1):** The attacker opens his own link in his own browser and
  reads his nonce. He posts id, token, principal and nonce cross-site from the victim's
  browser. A host that passes the form nonce as both arguments (`cookie_nonce =
  form_nonce`) signs the victim in as the attacker: `p1_misuse_signed_in_as_attacker=true`.
  **Reasoning:** The same happens if the `POST` handler calls `open_confirm` again ("to
  check the link") and uses `page.nonce()` for both, because the attacker posts the
  whole link.
- **Impact:** Login CSRF (A1) comes back with one plausible shortcut. On a Worker the
  developer parses the `Cookie` header by hand. If that is awkward, "use the form value"
  is a tempting shortcut, and every test still passes.
- **Fix:** Let `LinkConfirmation::new` take the raw `Cookie` request header and parse
  `__Host-sign-in-confirm` itself, so the cookie cannot come from the form by accident.
  Document "never call `open_confirm` in the `POST`". Add a test with a forged `POST`
  through the public helper.

### L4 — Double-clickjacking can still get the confirm click (Low)

- **Where:** README "The confirm page" (`README.md:146-160`, "No script submits it",
  `frame-ancestors 'none'`).
- **Reasoning (not run in a browser):** "Double-clickjacking" (published 2024) does not
  frame the page. The attacker's page asks for a double-click. On the first `mousedown` it
  sends a window that it opened (or its opener) to the confirm page of the attacker's own
  link. The second click lands on "Sign in". `frame-ancestors` does not apply, and the
  nonce is the victim's own, so the `POST` is valid. The result is login CSRF with one
  user gesture.
- **Impact:** The victim is signed in to the attacker's account. The attack needs user
  interaction and a well-placed button.
- **Fix:** In the page, keep the button disabled until the page itself sees a user
  activation (for example `pointermove` or `keydown` on the document, or about 500 ms after
  the page gets focus). A small inline script does this; it enables the button and does
  not submit the form. Show the address in large type.

### N1 — `SendLimits::decide` trusts the slice that the host passes (Note)

- **Run (P6a):** `decide(issued, Ok(&[1]))` without any batch releases the code
  (`code_is_some=true`), and no row is stored (`rows_stored=0`). **P6b:** `[1]` forged on a
  link-only challenge gives a code that the database never accepts.
- **Assessment:** These secrets cannot sign in, because `INSERT_CHALLENGE` needs the
  send row. The typestate stops accidental early sends. It does not stop a host that
  skips the batch, which can then mail without limit. State this in the doc of `decide`.

### N2 — The daily bounds are per sliding issue window (Note)

- **Run (P7):** 10 code mails at `t0` and 10 more at `t0 + 86 400` all carry a code. Their
  attempts fit in one 24-hour span (`t0 + 300` to `t0 + 86 700`). One 24-hour window can
  see up to 100 compared guesses for an address. The average stays 50 a day, so the
  yearly figure is right. Say "on average" in the README table, and "≥ 327 680" (or
  "about 330 000") addresses.

### N3 — The challenge lifetime has no upper bound (Note)

- **Run (P5):** `ChallengePolicy::new(Duration::from_secs(10¹²), 5)` is accepted.
  `expires_at` can then exceed `LATEST_UNIX_SECONDS`, and above about 9 × 10¹⁵ s it loses
  precision as a JS number. Only a host mistake gets there. Cap the lifetime (for
  example 1 day).

### N4 — The link is in the query string, which Cloudflare can log (Note)

- **Reasoning:** The README asks for "no logging of the query string". The Worker cannot
  prevent the platform from logging it: Workers Logs, Logpush (`ClientRequestURI`) and
  Tail record the URL with its query. Anyone with log access then holds a working link for
  10 minutes. Also, some mail scanners render the page and submit its form. That consumes
  the challenge, and the owner's code then stops working too. Document both. An option is
  to put the token in the URL fragment and copy it into the form with a small script.

### N5 — One confirm cookie for all links (Note)

- **Reasoning, consistent with P2:** The cookie name is fixed, so the newest confirm page
  in a browser wins. An attacker can force a top-level `GET` of his own link in the
  victim's browser while she has her page open. Her `POST` is then refused (no attempt is
  used), and she must reload. This is a small annoyance, not a lockout: opening the page
  counts nothing (`after_100_opens attempts=0 link_attempts=0`).

## Checked and found correct

- **`link_lookup`** (unkeyed SHA-256 of a 256-bit token, `issue.rs:150`). A database
  reader cannot invert it, and it does not help to forge the keyed `link_digest` (another
  key, another construction). Opening the page needs the token itself, because the server
  hashes what is presented. The value is as safe as the stored session-token digests. No
  `Statement::params()` holds a code, link token or nonce. Only digests and the marker are
  in them (`reserve.rs:87-96`, `:128-139`; `confirm.rs:39-50`).
- **An attacker with only the identifier** cannot open the page (no `link_lookup`). He
  cannot reserve a link attempt, because that needs the 256-bit nonce of an open page.
  He cannot touch the code attempts. Only a holder of the whole link can use up the five
  link attempts, and that holder can sign in anyway.
- **Nonce races.** Two tabs: only the newest page works, and the older `POST` uses no
  attempt. Attacker and owner both hold the link: either one can replace the other's
  nonce, and the first valid `POST` signs in. This is inherent in a bearer link.
- **`request_is_same_origin`** (`web.rs:38-46`) refuses `same-site` (sibling subdomains),
  `cross-site`, `Origin: null` and a request with neither header.
- **Debug and leaks.** No `Debug`, `Clone`, `Display` or serialization on
  `IssuedChallenge`, `Delivery`, `DeliverySecrets`, `PendingSession`, `OpenConfirm`,
  `LinkConfirmation`, `Reserve`, `Reservation`, `ReservedRow`, `ConsumeProposal`, `Redeem`
  or `Statement`. `Value` is `Copy` but has no `Debug`, and holds digests only.
- **Redeem batch.** It is all-or-nothing and a no-op on a lost claim (code reading plus
  the claim-expiry mutation above).

## Integration steps on D1, read as a host developer

| Step | Where a reasonable developer can still go wrong | Prevented? |
| --- | --- | --- |
| 4 Issue | Uses the full IPv6 address as the client: K becomes unbounded (M1). | Documented only. |
| 4 Issue | Calls `decide` without the batch, or with a forged slice (N1). | Harmless for sign-in. The mail limit is lost. |
| 5 Send | Enables Workers Logs or Logpush: the link is logged (N4). | Not prevented. |
| 7 Confirm `GET` | Forgets `set_cookie()`: nothing works. | Fails closed. |
| 8 Confirm `POST` | Fills the cookie nonce from the form, or calls `open_confirm` again (L3). | **Not prevented**; login CSRF returns. |
| 8 Confirm `POST` | Skips the same-origin check. | Safe: the nonce still binds. |
| 9 Redeem | Computes `requested_expires_at` in ms (L2). | **Not prevented**; the session never expires. |
| 9 Redeem | Checks only "the batch did not throw". | Safe: no session row, the cookie is useless. |
| 10 Check | Passes `now` in ms. | Fails closed (every session looks expired). |
| 11 Sign-out everywhere | Expects it to end an attack (L1). | Not prevented. |
| 12 Prune | Passes `now` in ms. | Refused. |

## Residual risks the owner accepts by shipping

1. A 6-digit code with per-address and per-client limits only. With a cheap client
   supply, an attacker takes over about N / 20 000 accounts a day (≈ 1.8 % of all accounts
   a year) while the attack runs. The app pays for 10 code mails per account per day (M1).
2. Mail bombing and lockout: about 50 requests from ≥ 5 clients block new mail to one
   address for a day, and K clients block K addresses a day. Each mail holds a working
   link for 10 minutes.
3. A link is a 10-minute bearer credential after one click on the confirm page, in any
   browser. Logs, scanners and forwarding expose it (N4). A user who clicks "Sign in" on a
   page for an address that is not theirs, by trickery (L4) or by mistake, is signed in
   to that account.
4. The security of the confirm step depends on the host reading the cookie correctly
   (L3) and rendering the page as documented. The crate cannot check that.
5. The reservation marker guards against mistakes, not against a host that forges rows
   (review 08 N1). A SQLite host that rolls back a reservation gets the attempt back.
6. The database and Worker clocks can differ by a few seconds at the edges of the expiry.
