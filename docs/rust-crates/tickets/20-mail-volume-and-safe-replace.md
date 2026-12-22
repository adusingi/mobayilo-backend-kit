---
type: Ticket
title: "20 — Network limits, a guarded key replace and the confirm page policy (0.3.0)"
description: What the first product that uses 0.2.0 found missing — a daily mail limit for a whole network, a client key for an IPv6 /48, a replace of an API key that cannot lose a race, a referrer policy that works in Chromium, and the display-text rule as a public function.
x-wayfinder-type: task
x-wayfinder-status: claimed
x-wayfinder-blocked-by: ["19"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:24:03+09:00" }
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
- [ ] A fresh agent reviewed the send limit and the guarded replace, and the fixes

## Outcome

Worker, branch `feat/kit-0.3`, six commits.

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

**Not done:** the review by a fresh agent (the worker may not start agents). **Not
verified:** CI on GitHub, a deployed Worker, D1 in the cloud (the plan of `RECORD_SEND`
was checked on local D1 only), Firefox and Safari.

