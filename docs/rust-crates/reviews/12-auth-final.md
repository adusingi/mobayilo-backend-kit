---
type: Review
title: "Security review 12: final acceptance review of the ticket 12 hardening (passwordless-auth, passwordless-sqlite)"
description: Independent attack on what ticket 12 changed — code rations and the app-wide cap, the crate's own request parser, session and challenge lifetimes, sign-out everywhere — with SQL-guard mutations, race probes and a verdict.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T07:20:22+09:00" }
---

# Security review 12: final review of the ticket 12 hardening

Branch `feat/rust-crates-integration` at `b394e47`. The reviewer wrote none of this code
and did none of reviews 04, 08 or 10. Scope: `crates/passwordless-auth` and
`examples/passwordless-sqlite`, limited to what ticket 12 changed, plus a regression
check of the earlier guards. Decisions N1–N5 of `decisions.md` are not argued here; I
only checked that the code does what they say.

Method: I read every source file in scope, the README, ticket 12, review 10 and
`decisions.md`. I copied the workspace to the git-ignored `target/scratch/auth-final/ws`
and added two probe files there (`crates/passwordless-auth/src/tests/auth_final.rs`,
`examples/passwordless-sqlite/src/tests/auth_final.rs`). A script
(`target/scratch/auth-final/bin/mutate.py`) applied 36 mutations one at a time, ran
`cargo test -p passwordless-auth -p passwordless-sqlite`, and restored each file. The
copy of both source trees is byte-equal to the repository afterwards, except for the
two probe files and one `mod auth_final;` line in each `tests.rs`. "Run" means a probe or mutation produced the output quoted. "Reasoning"
means I did not run it.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --workspace --all-features` | Pass: 226 tests, 0 failed |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Pass (exit 0) |
| `cargo audit` | Pass (196 crates, no advisory, exit 0) |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok` |

Toolchain: rustc 1.99.1.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `passwordless-auth` | **Accept after fixes** | M1 and L1–L3 are fixed, and every guard that I mutated except four (all defence in depth, see N4) fails a test. There is no Critical, High or Medium finding. Before the first release, fix two small things: the README text about the app-wide denial (L1), and make the `LinkOnly` policy come from one value (L2). The notes do not block. |
| `passwordless-sqlite` (example) | **Accept** | It uses one `SendLimits` value for the batch and for `decide`. It runs the issue and redeem batches as `BEGIN IMMEDIATE` units. Its tests kill the guard mutations listed below. |

"Risks you accept" is **not complete**. It is missing the app-wide mail volume and the
fact that the code denial lasts as long as the attack runs (L1). See the last section.

## Status of the findings of review 10

| Finding | Status | Evidence |
| --- | --- | --- |
| **M1** no app-wide ceiling | **Fixed** | `RECORD_SEND` (`sql/sends.rs:19-38`) counts the code mails per address (`:22-23`), per principal (`:24-25`) and for the app in the last hour (`:26-27`, `< ?13`), all in the one `INSERT … SELECT` that is step 1 of the issue batch. `INSERT_CHALLENGE` (`sql/challenge.rs:24-30`) takes the code limit from the stored `with_code`, so the database decides, not the host. **Run (race, 32 connections, rollback journal and WAL):** 64 parallel issues with C = 5 gave exactly 5 code mails. 48 parallel issues to one address from 48 clients gave exactly 3. `RECORD_SEND` alone in autocommit (no `BEGIN IMMEDIATE`), 96 parallel requests with C = 7: exactly 7 rows with `with_code = 1`. **Mutations (run):** app cap removed (2 tests fail), app window 60 s (1), window edge `>=` (2), principal ration removed (1), link-only row keeps the code limit (3), `LinkOnly` builder binds the ration (1), `decide` ignores `LinkOnly` (1), `decide` sends a code on `[2]` (1), `decide` takes the first of many rows (1). The README bounds are right (see below). |
| **L1** sign-out everywhere leaves challenges | **Fixed** | `retire_principal_sessions` (`sql/session.rs:72-78`) returns `[RETIRE_PRINCIPAL_SESSIONS, CONSUME_PRINCIPAL_CHALLENGES]` for one batch. **Run (40 rounds):** a proven redeem batch and the sign-out batch were run at the same time on separate connections. The redeem ran first 15 times and the sign-out first 25 times. Afterwards there were 0 live sessions and 0 open challenges of the principal in every round. **Mutations (run):** a no-op consume (2 tests fail); consume for every principal (1). An issue that commits after the sign-out batch makes a new, open challenge (40 of 40 rounds in my probe). That is correct: it is a new request, and its code and link go to the mailbox. |
| **L2** session expiry in ms | **Fixed** | `SessionLifetime` (`session.rs:17-41`); `INSERT_SIGNED_IN_SESSION` uses the database clock plus `?6` (`sql/challenge.rs:56-66`). **Run:** `0`, `0.999 s`, `400 d + 1 s` and `Duration::MAX` are refused. `1 s` and `400 d` are accepted, and so is `400 d + 0.5 s`, which becomes 34 560 000 s. The challenge policy refuses `0`, `0.5 s`, `3 601 s` and `MAX`, and accepts `3 600.9 s` (`issue` uses the whole seconds). At the largest `now`, `expires_at` = 100 000 003 599. That is far below 2⁵³. **Mutations (run):** session lifetime × 1000 (3 tests fail); no session maximum (1); no challenge maximum (1). |
| **L3** nonce from the wrong place | **Fixed**, with N1 | `from_post` (`sql/confirm.rs:176-200`) parses the `Cookie` header and the body itself. `CookieNonce` and `FormNonce` (`:126-148`) are private: safe code outside the crate cannot make or swap them. The parameters `Option<&str>` and `&str` have different types, so an accidental swap of the two arguments does not compile. **Mutations (run):** any method on `open_confirm` (1 test fails); any method on `from_post` (1); nonce compared with itself (2); cookie nonce taken from the form (3); duplicate cookies take the first (1); repeated form fields allowed (1); one fixed cookie name (2). |
| **L4** double-clickjacking | **Documented** (cannot be enforced by the crate) | README `:172-175`, and "Risks you accept" item 4. |
| N1–N5 (notes) | N1 documented (`limits.rs:198-202`); N2 bounds per window (README `:210-234`); N3 challenge maximum of 1 h (`record.rs:17-23`); N4 README `:178-187`; N5 one cookie per challenge (`sql/confirm.rs:31-33`; see N3 below). | Read; mutations above. |

### The README bounds, recomputed

R = 3, C = 1 000, A = 5, L ≤ 1 h. `RECORD_SEND` allows at most R code mails per address
(and per principal) in any half-open interval `(x, x + 86 400]`, and at most C for the
app in any `(x, x + 3 600]`. The attempts in a window `[w, w + 86 400)` come from codes
issued in `(w − L, w + 86 400)`. That span is at most 25 hours long. Two daily intervals
cover it, so at most 2 · R = 6 codes per address, which is 30 compared guesses. 25 hourly
intervals cover it, so at most 25 · C = 25 000 codes for the app. One guess wins with
chance 10⁻⁶ (the code is uniform: rejection sampling, `random.rs:14-39`). The union
bound gives T ≤ A · min(25 · C, 2 · R · N) · 10⁻⁶. For N = 1 000 that is 5 · 6 000 ·
10⁻⁶ = 0.03. For N = 10⁶ it is 5 · 25 000 · 10⁻⁶ = 0.125. On average: 5 · min(24 000,
3 000) · 10⁻⁶ = 0.015 and 5 · 24 000 · 10⁻⁶ = 0.12. A year per address is 15 · 366 =
5 490 guesses, a chance of 0.549 %. The break point R · N = 24 · C is at N = 8 000.
**All the README numbers are right.** They hold for the default A and L. A host that
raises the attempt limit scales them linearly, and the README says that A is a default.

## New findings

No Critical, High or Medium finding.

### L1 — The README understates the app-wide code denial, and the app-wide mail volume is not in "Risks you accept" (Low)

- **Where:** `crates/passwordless-auth/README.md:271-273` (risk 2), `:274-276` (risk 3);
  the limits in `sql/sends.rs:28-37`.
- **Reasoning, from the SQL and the defaults (not run at scale):** To fill C = 1 000
  code mails in one hour, an attacker needs ≥ 100 clients (10 per client per hour) and
  ≥ 334 addresses or principals (3 code mails each per day). To keep codes off for a
  whole day, the attacker needs ≥ 480 clients (50 per client per day) and ≥ 8 000
  addresses. An IPv6 /48 has 65 536 /64 clients. If the host mails addresses that have
  no account (sign-up by magic link), the addresses cost nothing too. So the denial
  lasts **as long as the attack runs**, not "until the hour passes", and it costs the
  attacker almost nothing. The link still signs users in (decision N4). But users
  whose mail scanner submits the confirm form (README `:184-187`) then cannot sign in
  at all while the attack runs. Also, no limit counts the mails of the whole app. Each
  client may cause 50 mails a day, so K clients cause 50 · K mails a day (3.3 million
  a day for a /48). The application pays this cost in its ZeptoMail bill and its
  sender reputation. Risk 3 speaks only of one address.
- **Impact:** The owner accepts a risk that is larger than the text says. This is a
  documentation problem: the takeover bounds are correct.
- **Fix:** In risk 2, write "as long as the attack runs; it needs about 100 clients per
  hour and 8 000 addresses per day, which one IPv6 /48 and a sign-up form give for free;
  users whose mail scanner submits forms cannot sign in meanwhile". Add a risk: "no
  limit counts all emails of the app; K clients cause up to 50 · K emails a day". You
  can also add an optional app-wide mail cap to `RECORD_SEND` (a 14th parameter) or
  limit clients by /48 as well as /64.

### L2 — `LinkOnly` depends on the host using one `SendLimits` value in two places (Low)

- **Where:** `sql/sends.rs:78-81` (the builder reads `send.limits`), `limits.rs:203-212`
  (`decide` reads `self`); README step 4 (`:106-112`) uses both.
- **Reproduction (run, `p_link_only_mismatch_keeps_a_comparable_code`):** I built the
  `SendSubject` with `SendLimits::default()` and called `decide` on
  `SendLimits::default().with_code_policy(CodePolicy::LinkOnly)`. The output was
  `mailed_code=false attempt_limit=5 guess_reserved_and_compared=true`. The email had
  no code, but the stored challenge accepts 5 code guesses from the attacker's browser.
- **Impact:** A host that sets `LinkOnly` in one place only believes that T = 0 (README
  `:234`, decision N3), but it gets the rationed rate (≤ 0.12 takeovers a day). Nothing
  shows the mistake, because every email is link-only. The example does it right
  (`store.rs:116-123`).
- **Fix:** Use one source of truth. For example, let `sql::issue` return a value that
  holds the limits and gives `decide`, or remove the policy check from `decide`: the
  database already decides through `with_code` and `INSERT_CHALLENGE`. Add a test with
  the two values different.

### N1 — The body is not checked as `application/x-www-form-urlencoded`; the test `l3_a_cookie_header_filled_from_the_form_binds_nothing` claims too much (Note)

- **Where:** `request.rs:10-25`; `tests/request.rs:13-23`.
- **Reproduction (run, `p_text_plain_body_passed_as_cookie_header_binds_attackers_nonce`):**
  This is the body of a cross-site `enctype="text/plain"` form (or of a `no-cors`
  `fetch`): `id=<id>&token=t&principal=user-1&nonce=<N>&x=;__Host-sign-in-confirm-<id>=<N>;\r\n`.
  An honest host binds nothing (`honest_host_binds=false`). A host that passes the
  body where the `Cookie` header goes binds the attacker's nonce
  (`body_as_cookie_header_binds=true`). This brings back the login CSRF of review 10 L3.
  The test passes only because its body has no `;`.
- **Impact:** Only a host that puts the body in the cookie argument and also skips
  `request_is_same_origin` is affected. Ticket 12 accepts this case ("fabricates a
  `Cookie` header … on purpose"), but the test name says that it is safe.
- **Fix:** In `fields` for the body, refuse any byte that a browser's urlencoded
  serializer never sends (raw `;`, space, CR, LF, and so on: allow only
  `A–Z a–z 0–9 * - . _ + % & =`). Then a `text/plain` body cannot get in. Rename the
  test, or add the crafted body to it.

### N2 — No input size bound in the parser (Note)

- **Where:** `request.rs:10-68`; README step 8 (`:132-135`, `req.text()` with no limit).
- **Run (`p_long_inputs_are_linear`):** Parsing is linear. A release build on the
  review machine took 5.2 ms for a 1 MB body or header and 47 ms for 10 MB. A debug
  build took 680 ms for 10 MB. On a Worker the body can be up to 100 MB, and the code
  runs as wasm. The query is limited by the 16 KB URL limit of Cloudflare.
- **Fix:** Refuse a body above a few KB in `from_post`, or tell the host in step 8 to
  check `Content-Length` (for example ≤ 4 096 bytes) before `req.text()`.

### N3 — Confirm cookies accumulate, one per opened link (Note)

- **Where:** `sql/confirm.rs:31-33`, `:83-86` (the name includes the id; `Max-Age` 600 s).
- **Reasoning (not run in a browser):** Before N5, a forced `GET` replaced the one
  cookie. Now each forced top-level `GET` of a different link of the attacker adds a
  cookie for 10 minutes. The attacker can open one pop-up window and navigate it many
  times. With the default limits, 180 links in one hour need about 18 /64 clients. Each
  cookie is about 125 bytes, so 180 cookies make a `Cookie` header of about 22 KB on
  every request to the site. Chromium and Firefox keep about 180 cookies per domain and
  delete old ones when there are more. I did not check which cookies a browser deletes
  first, or whether the request then goes over a header limit. Either one can sign the
  victim out or break the site for about 10 minutes.
- **Fix:** Limit the number of names. For example, name the cookie by the first hex
  digit of the id (at most 16 cookies, and two open links rarely share a name). Or
  clear the other confirm cookies when a page is opened.

### N4 — Four guard mutations survive: defence in depth, not pinned by a test (Note)

- **Run:** (a) `RESERVE_CODE_ATTEMPT` without `expires_at > ?4` (`sql/reserve.rs:18`):
  0 tests fail. `evaluate` (`evaluate.rs:47`, its own mutation fails 2 tests) and the
  claim with the database expiry (mutation fails 2 tests) still refuse. (b) The address
  code ration removed, or its window cut to 1 hour (`sql/sends.rs:22-23`): 0 tests fail,
  because in every test the address is also the principal, so the principal ration
  binds. (c) The cookie-name match changed to a prefix match (`request.rs:64`): 0
  tests fail.
- **Fix:** Add a test for each: an expired code reservation returns no row; one
  address used with two principals still gets at most R codes; a cookie named
  `<name>x` or `x<name>` does not match.

### N5 — The confirm cookie lives 10 minutes even when the challenge lives up to 1 hour (Note)

- **Where:** `sql/confirm.rs:84` (`DEFAULT_LIFETIME`, not the lifetime of the challenge).
- **Reasoning:** A host with a 1-hour policy shows a page whose `POST` fails after 10
  minutes. No attempt is used, because the cookie is missing and so `?7` is `NULL`. The
  user must reload. There is no security effect. State it, or set `Max-Age` to
  `MAX_CHALLENGE_LIFETIME`.

## Checked and found correct

- **Fail closed, never "send with code".** No row → refuse. More than one row or a
  storage error → refuse. Any single value other than `1` → link-only. A `NULL` limit
  (a broken adapter) makes `with_code` `NULL`, which the `NOT NULL` and `CHECK` of
  `passwordless_sends` refuse, so the batch fails and the request is refused. A forged
  `[1]` gives a code that the database never compares (`INSERT_CHALLENGE` uses the
  stored `with_code`).
- **`LinkOnly` with one `SendLimits`** binds 0 for `?11` and `?13`. `count < 0` is never
  true, so `attempt_limit` = 0 (test `m1_the_link_only_policy_never_sends_a_code`; the
  builder and `decide` mutations each fail a test).
- **Index.** `passwordless_sends_codes (app, with_code, sent_at)` serves the app-wide
  count. Under the cap that range holds at most C rows, so the cost per issue is at
  most C index entries.
- **Cookie parser (run).** It accepts the exact name with optional outer whitespace. It
  refuses `name = value`, a quoted value, a duplicate, `<name>x`, `x<name>`, an
  upper-case name or nonce, `%20` after the value, and `,other=1`. Duplicate cookies
  are not a lockout tool: `__Host-` stops a sibling or a network attacker from
  planting one. A form nonce in percent-encoding binds, which is correct. A repeated
  field is refused also when the name is encoded (`%69d`).
- **Methods.** Only `GET` (exact case) opens the page, and only `POST` reserves.
  `HEAD`, `get` and `post` are refused, so a scanner's `HEAD` does not replace the
  nonce. Workers give the method in upper case.
- **Challenge id.** `valid_identifier` (`random.rs:78-87`) needs the exact lowercase v4
  form before the id goes into a cookie name, so there is no header injection.
- **Redeem at database time, browser binding, attempt reservation, confirm nonce:**
  every mutation listed above fails at least one test, except N4 (a).
- **Decisions N1–N5** are in the code as stated. One small difference in wording: N4
  says that the crate "refuses only past 50 emails per address per day". The per-client
  and per-address-and-client caps also refuse. Those caps count the asking client, so
  they do not let an attacker lock the owner out.

## "Risks you accept": complete?

Items 1 and 3–8 are correct. Item 2 is too weak, and one risk is missing (L1):

- **Change item 2:** the denial lasts as long as the attack runs, costs about 100
  clients per hour, and stops sign-in for users whose mail scanner submits forms.
- **Add:** no limit counts all emails of the app. K clients cause up to 50 · K emails a
  day, and the application pays for them.
- **Add, or fix by L2:** `LinkOnly` is safe only if the same `SendLimits` goes to
  `sql::issue` and to `decide`.
- **Optional (N3):** many forced confirm pages fill the cookie jar of the site for
  about 10 minutes.
