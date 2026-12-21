# Log

## 2026-12-22

- Decisions N1–N9 recorded in `decisions.md` and confirmed by the owner (code ration, app-wide cap, `past_due` grace, D1 and SQLite only, money records kept).
- Ticket 12 resolved: review 10 findings closed test-first. M1 code ration 3 per address and principal a day, app-wide 1 000 code mails an hour in the issue batch, `CodePolicy::LinkOnly`; L1 sign out everywhere also consumes open challenges; L2 session lifetime as `SessionLifetime` (max 400 days) on the database clock, challenge lifetime max 1 hour; L3 the crate parses the raw `Cookie` header, form body and query and checks the method; N5 one confirm cookie per challenge. README: bounds per 24-hour window, "Risks you accept", contract frozen for the first release. Every gate passes (passwordless-auth 35, passwordless-sqlite 48).
- Ticket 13 resolved: third-round payment findings fixed test-first. P-M1 refund, dispute and failed-refund rows are never pruned; P-M2 the `past_due` window starts at the database clock of the first stored `past_due` and only a stored paying state clears it; P-L1 opaque `CustomerBinding` from its own query row, lookup made from it; P-L2 `decide_refresh` always ends in `Apply` or `Hold` (held rows ask for no refresh); P-L3 unreadable disputes stored as open, release refused while one is open; notes: redacted `Statement` `Debug`, terminal without items, ordering gaps. Contract frozen for the first release.

## 2026-12-22

- Ticket 10 resolved: review 08 findings closed test-first. A1 confirm page bound to its browser by a one-time nonce (needs the whole link); A2 link-only email past 10 code mails per address or principal, refused only past 50 mails; A3 redeem claim on the database clock, one batch per proposal; A4 sign-out statements; A5 guard tests; N2 separate link attempts; `now` must be seconds. Every gate passes (passwordless-auth 28, passwordless-sqlite 39, mail-delivery 36).

## 2026-12-22

- Ticket 11 resolved: second-round payment findings fixed. R-M1 the top-up endpoint ignores the application's own subscription Checkout; R-M2 subscription fetches are ordered by a row revision read before the fetch and by Stripe's facts (undecided → `unsettled` → `RefreshFirst`), proven over every schedule with late fetches and skewed clocks; R-M3 `PastDuePolicy` (default 7 days, at most 31); R-L1–R-L3 and R-N1–R-N6. Payment tests 58 → 79; every gate passes.

## 2026-12-21

- CTO review: ticket 04 (two independent security reviews) found High findings in sign-in and in the Stripe crates; tickets 08 and 09 opened. Ticket 08 reviewed (gates re-run, 114 tests, reservation SQL read) and merged.
- Ticket 08 resolved: review 04 findings closed test-first. H1: at most 5 comparisons per challenge on D1 (attempt reserved before every comparison; D1 model with 1 000 interleaved requests). M1: code bound to the asking browser; links only through a confirm page that shows the address. L1, L2 (limits per address and client), L3 (prune sessions), L4 (Mailpit switch and production guard). Every gate passes (114 tests).
- Ticket 09 resolved: payment crates fixed for review findings H1, H2, M1–M4, L1–L6, N1–N5. Top-up credit is exactly-once in a D1/SQLite SQL contract (guard on the purchase row; refunds and disputes stored by PaymentIntent); subscriptions verify first and decide on a fresh lookup with one guarded row per subscription; `examples/payments-sqlite` proves it D1 style. Payment tests 24 → 58; every gate passes.
- Ticket 02 resolved: mail-delivery default endpoint `https://api.zeptomail.com/v1.1/email` (configurable, validated), Mailpit HTTP transport (loopback only), `MailTransport::from_vars` selection rule with explicit `NotConfigured`, transport port for Worker `fetch`; README and CHANGELOG. Every gate passes (69 + 33 tests).
- Ticket 03 resolved: passwordless-auth on RustCrypto builds for wasm32 with no consumer action; D1/SQLite storage contract in `sql` (guarded claim plus session insert in one batch); fail-closed send limits; D3 defaults (5 attempts); neutral key salt; README and CHANGELOG. Tests 45 → 68; every gate passes.
- CTO review of ticket 07: all gates re-run and pass (fmt, clippy all features, 45 + 5 tests, audit, deny); no file over 300 lines. Licence is Apache-2.0 (owner). Tickets 02 and 03 start in parallel worktrees.
- Ticket 07 resolved: every gate passes (fmt, clippy native and wasm32, 45 + 5 tests, audit, deny). Shared caret dependencies, yanked and vulnerable releases replaced, `deny.toml`, Rust 1.99.1 toolchain, licence Apache-2.0 with `crates/LICENSE` (owner decision), docs on every public item, no file over 300 lines, neutral names in tests and examples.
- CTO review of ticket 01: import verified (sources identical, 45 tests pass). Ticket 07 opened for the mechanical gates that fail; 02 and 03 now wait for 07.
- Ticket 01 resolved: seven Rust packages imported into `crates/` and `examples/` with a Cargo workspace and `crates/PROVENANCE.md`. Tests and fmt pass; clippy, audit and deny fail; `passwordless-auth` does not build for wasm32. Source docs not imported (local paths, factory notes).
- Bundle created. Owner decisions recorded in the map (home, stack rule, CTO and worker model, quality gates). Tickets 01–06 opened.
