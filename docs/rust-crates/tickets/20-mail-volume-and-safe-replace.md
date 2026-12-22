---
type: Ticket
title: "20 — Network limits, a guarded key replace and the confirm page policy (0.3.0)"
description: What the first product that uses 0.2.0 found missing — a daily mail limit for a whole network, a client key for an IPv6 /48, a replace of an API key that cannot lose a race, a referrer policy that works in Chromium, and the display-text rule as a public function.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["19"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T22:28:33+09:00" }
---

# 20 — Network limits, a guarded key replace and the confirm page policy (0.3.0)

## Scope

1. **`rate-limit`: a key for the network of a client.** An IPv6 address is cut to its /48; an IPv4 address, also an IPv4-mapped one, stays whole. A client key and a network key can never be equal text. An unknown address goes to the same shared key as today.
2. **`passwordless-auth`: a daily limit for a network.** `SendLimits` and `SendSubject` count the emails of one network in the last 24 hours, in the same atomic statement as the other limits. Default: 200 a day for one network, a host can change it. The refusal is the same neutral one. A migration for existing databases, safe to apply to a table with rows; old rows have no network and count for none.
3. **`api-tokens`: a guarded replace.** A create that revokes the active keys and inserts the new one only while the newest active key is the one that the user saw (or none). Else it inserts nothing and revokes nothing. One batch, correct when two run at the same time.
4. **`passwordless-auth` README and starter: the confirm page.** `Referrer-Policy: no-referrer` makes Chromium send `Origin: null` on the form `POST`, and `request_is_same_origin` then refuses it. The value is `strict-origin`: the `Referer` is only the origin, and `Origin` stays. It applies to every answer of the sign-in paths, error pages too. The starter gets a browser test of the code and the link in Chromium, because curl did not find this.
5. **`mail-delivery`: the display-text rule as public functions**: check a text, and clean a text (remove what the rule refuses, limit the length).
6. Version 0.3.0, CHANGELOG of each changed crate with the steps for a host that uses 0.2.0, READMEs, and the starter.

## Done when

- [x] Each point has a test that failed before it
- [x] Two creates and two sends at the same time are tested on real SQLite
- [x] The migration is tested on a database of 0.2.0 with rows
- [x] All gates pass, and the starter end-to-end and browser tests
- [x] A fresh agent reviewed the send limit and the guarded replace. The fixes had tests and a check by the CTO, no second review: decision of the owner, 2026-12-22

## Outcome

Worker, branch `feat/kit-0.3`. Round 1: six commits; the fix round: see "Review 20".

- **`rate-limit`:** `NetworkKey::from_address`: IPv6 /48 (`network:2001:db8:1::/48`), IPv4
  and IPv4 inside IPv6 whole, `network:unknown` for an unknown address. The prefix
  `network:` keeps it unequal to every `ClientKey` (tested).
- **`passwordless-auth`:** `SendLimits::with_network_per_day` and `network_per_day`,
  default 200 (`DEFAULT_NETWORK_MAILS_PER_DAY`). `RECORD_SEND` has `?14` (network digest)
  and `?15` (limit) and counts the network in the same guarded insert. New field
  `SendSubject::network_digest` (breaking). `sql::MIGRATION_0_3` adds the nullable column
  and the index `passwordless_sends_network`. The confirm page guide moved to
  `docs/confirm-page.md`, so the README stays under 300 lines.
- **`api-tokens`:** `CreateMode::Replace { newest_seen: Option<i64> }` (breaking).
  The batch is `INSERT_REPLACING_TOKEN` (inserts only while `coalesce(max(id), 0)` of the
  active tokens equals `newest_seen`, 0 for none), then `REVOKE_REPLACED_TOKENS` (revokes
  only active tokens with a lower id than the new row; without the new row it revokes
  nothing). The `id` is in the first result for both modes.
- **`mail-delivery`:** `is_display_text` and `clean_display_text(text, max_bytes)`.
- **Starter:** `NetworkKey` in the issue route; migration `0002` (= `MIGRATION_0_3`, checked
  at build time); `Referrer-Policy: strict-origin` in the header **and** in the
  `<meta name="referrer">` of every page (the meta also said `no-referrer`);
  `scripts/serve.sh` (shared start-up, every port configurable), `scripts/browser.sh` and
  `browser.mjs` (Playwright 1.66.1, pinned); CI runs the browser test with a pinned Mailpit
  (sha256 checked).
- **Tests that failed first:** the browser test gave `403` on the email form with
  `no-referrer` (Chromium sent `Origin: null`). Mutations that remove each replace guard,
  or the network count, make the real-SQLite tests fail. Query plans with 1 000 000 other
  rows and `ANALYZE`: every count uses an index (`plans.rs` in both SQLite examples).
- **Checks (local, 2026-12-22):** fmt; clippy native and wasm32 (as CI); 460 workspace
  tests; `cargo audit` and `cargo deny check` (workspace and starter; the starter has the
  old allowed warning RUSTSEC-2026-0543 for `chrono`); wrangler dry-run; e2e 45 of 45;
  browser 19 of 19 (Chromium 161); `site/build.py`; actionlint.

### Review 20

A fresh agent reviewed round 1 (`docs/rust-crates/reviews/20-network-limit-and-replace.md`).
The fixes have tests and a check by the CTO. **The owner decided that no second review
looks at this version**, so the fixes had no review by an agent.

- **A1 / L5 (`serve.sh`):** `stop_group` waits at most 15 s until each process group has
  ended (then `SIGKILL` with a message); `start_mailpit` and `start_worker` refuse a busy
  port and wait until their own process answers, and stop with the log tail when it ends.
  e2e then browser directly after each other, three times: 49/49 and 19/19 each time.
  With port 18028 in use: "port 18028 is already in use", exit 1, no process left.
- **A2:** the title of risk 11 no longer says "One client"; four /64 clients of one /48
  can stop the emails of that /48 for a day, one client sends at most 50.
- **A3:** the link routes of `sign-in-bench` are in `src/link.rs`; `main.rs` has 230 lines.
- **H1:** a unary `+` on `with_code` in the two code counts (address, principal) only. The
  plan test (1 000 000 rows, every 41st with a code) checks the index of each of the nine
  counts with no statistics and after `ANALYZE`; it failed before with
  `passwordless_sends_codes`. Local D1, bound values, the data of the review (100 000
  rows, 24 000 with a code): rows_read 51 607 before, 3 609 after (3 617 after
  `PRAGMA optimize`). Survey of every other statement of `passwordless-auth` and
  `api-tokens` (SQLite 3.54, no statistics): no other tie between two indexes. Scans that
  are not ties and were there before: `PRUNE_CHALLENGES`, `PRUNE_SENDS`,
  `PRUNE_AUTHENTICATION_CAUSES` (daily cron), `RETIRE_PRINCIPAL_SESSIONS` (scans
  `browser_sessions`), `CONSUME_PRINCIPAL_CHALLENGES` (the app prefix of the key only),
  `LIST_TOKENS` (a temporary b-tree for the order). Not changed: a schema change.
- **M1:** the starter answers `LimiterUnavailable` (also an unexpected result) with the 503
  page and one log line `send limit: storage failed` without values; `LimitReached` keeps
  the neutral answer. e2e section 8 (a database without 0002) tests it. The README tells a
  host to do the same; the CHANGELOG shows what the wrong order looks like.
- **M2:** the CHANGELOG has seven upgrade steps. I followed them on a fresh copy of the
  0.2.0 starter (twice, the second time after the last crate change). Before: two build
  errors (no `network_digest`; the assert of `MIGRATION_MATCHES_SCHEMA`). I did steps 1, 2,
  4, 5 and 6 (0002 copied, the check of 0002 in `store.rs`, only the comment of 0001,
  `NetworkKey`, `strict-origin` in the header and the meta, the 503 for a failed
  limiter). Then it builds, wasm clippy is clean, e2e 49/49 and browser 19/19. For the
  tests I had to copy the 0.3.0 scripts and `package.json`/lock: the 0.2.0 `e2e.sh`
  cannot set the inspector and SMTP ports, and 0.2.0 has no browser test.
- **M3:** README, CHANGELOG and doc comments say that after an unknown outcome a second
  run with no row means "maybe stored". `Create::find_new` (`FIND_NEW_TOKEN`, by the
  digest of the new token) tells the two cases apart; the example tests the retry.
- **L1:** `create` returns `Create`; `Create::stored_id` reads the results of both modes,
  used in the README and the example.
- **L2:** risk 2 has the network numbers; risk 11 is correct (see A2). The risks moved to
  `crates/passwordless-auth/docs/risks.md` (README under 300 lines).
- **L3:** without a network the host passes the client digest, never a constant
  (README, CHANGELOG). A test with five clients over hours: each sends exactly 50; a
  constant network makes it fail.
- **L4:** the rule also refuses U+115F, U+1160, U+3164, U+FFA0, U+206A to U+206F, U+FFF9
  to U+FFFB, U+2800 and the tag characters U+E0000 to U+E007F, so the flags of England,
  Scotland and Wales are refused (the CHANGELOGs say it as a change for callers). A test
  of every character keeps the copy in `passwordless-email` equal to `mail-delivery`.
- **Checks after the last commit (local, 2026-12-22):** fmt; clippy native and wasm32;
  470 workspace tests; `cargo audit` and `cargo deny check` (workspace and starter; the
  starter keeps the allowed warning RUSTSEC-2026-0543 for `chrono`); starter fmt, wasm
  clippy and wrangler dry-run; `site/build.py`; actionlint; OKF check; then e2e 49 of 49
  and browser 19 of 19 directly after each other.

**Not verified:** CI on GitHub, a deployed Worker, D1 in the cloud (the plans and
rows_read were checked on local D1 only), Firefox and Safari.

