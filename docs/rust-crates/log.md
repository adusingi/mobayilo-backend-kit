# Log

## 2026-12-22

- Ticket 11 resolved: second-round payment findings fixed. R-M1 the top-up endpoint ignores the application's own subscription Checkout; R-M2 subscription fetches are ordered by a row revision read before the fetch and by Stripe's facts (undecided → `unsettled` → `RefreshFirst`), proven over every schedule with late fetches and skewed clocks; R-M3 `PastDuePolicy` (default 7 days, at most 31); R-L1–R-L3 and R-N1–R-N6. Payment tests 58 → 79; every gate passes.

## 2026-12-21

- Ticket 09 resolved: payment crates fixed for review findings H1, H2, M1–M4, L1–L6, N1–N5. Top-up credit is exactly-once in a D1/SQLite SQL contract (guard on the purchase row; refunds and disputes stored by PaymentIntent); subscriptions verify first and decide on a fresh lookup with one guarded row per subscription; `examples/payments-sqlite` proves it D1 style. Payment tests 24 → 58; every gate passes.
- Ticket 02 resolved: mail-delivery default endpoint `https://api.zeptomail.com/v1.1/email` (configurable, validated), Mailpit HTTP transport (loopback only), `MailTransport::from_vars` selection rule with explicit `NotConfigured`, transport port for Worker `fetch`; README and CHANGELOG. Every gate passes (69 + 33 tests).
||||||| b792a8c
- Ticket 03 resolved: passwordless-auth on RustCrypto builds for wasm32 with no consumer action; D1/SQLite storage contract in `sql` (guarded claim plus session insert in one batch); fail-closed send limits; D3 defaults (5 attempts); neutral key salt; README and CHANGELOG. Tests 45 → 68; every gate passes.
- CTO review of ticket 07: all gates re-run and pass (fmt, clippy all features, 45 + 5 tests, audit, deny); no file over 300 lines. Licence is Apache-2.0 (owner). Tickets 02 and 03 start in parallel worktrees.
- Ticket 07 resolved: every gate passes (fmt, clippy native and wasm32, 45 + 5 tests, audit, deny). Shared caret dependencies, yanked and vulnerable releases replaced, `deny.toml`, Rust 1.99.1 toolchain, licence Apache-2.0 with `crates/LICENSE` (owner decision), docs on every public item, no file over 300 lines, neutral names in tests and examples.
- CTO review of ticket 01: import verified (sources identical, 45 tests pass). Ticket 07 opened for the mechanical gates that fail; 02 and 03 now wait for 07.
- Ticket 01 resolved: seven Rust packages imported into `crates/` and `examples/` with a Cargo workspace and `crates/PROVENANCE.md`. Tests and fmt pass; clippy, audit and deny fail; `passwordless-auth` does not build for wasm32. Source docs not imported (local paths, factory notes).
- Bundle created. Owner decisions recorded in the map (home, stack rule, CTO and worker model, quality gates). Tickets 01–06 opened.
