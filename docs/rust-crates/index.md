---
okf_version: "0.3"
title: Shared Rust crates
description: Map, tickets and log for the shared backend crates of the mobayilo design system.
---

# Shared Rust crates

* [Map: shared Rust crates](map.md) - Why and how the shared backend crates are built, verified and published, with decisions, quality gates and ticket order.
* [Decisions taken for the owner on 2026-12-22](decisions.md) - The design decisions that the CTO session took while the owner was away, with the reason and the effect of each one, confirmed by the owner.

## Tickets

* [01 — Import the software-factory crates](tickets/01-import-factory-crates.md) - Join the software-factory crate lines into one Cargo workspace under crates/ and prove that they build and pass tests, native and wasm32.
* [02 — mail-delivery to the stack rule](tickets/02-mail-delivery.md) - ZeptoMail default endpoint, Mailpit HTTP transport and a Worker transport for mail-delivery.
* [03 — passwordless-auth for Workers](tickets/03-passwordless-auth-workers.md) - Make passwordless-auth build and run on Cloudflare Workers with a D1 and SQLite storage contract.
* [04 — Independent security review](tickets/04-security-review.md) - A fresh reviewer checks every crate against the security gate before the owner accepts it.
* [05 — Example Worker and measurements](tickets/05-example-worker.md) - One example Worker that uses all crates together, with CPU time and Wasm size recorded.
* [06 — Backend pages on the design-system site](tickets/06-site-backend-pages.md) - Public documentation pages for the backend crates on the design-system website.
* [07 — Workspace baseline: dependencies, lints, licence, public-repo hygiene](tickets/07-workspace-baseline.md) - Make the imported workspace pass every mechanical gate before feature work starts.
* [09 — Fix the security review findings in the Stripe crates](tickets/09-payments-review-fixes.md) - Close findings H1, H2, M1–M4, L1–L6 and the notes of the payments security review, and add a reference D1/SQLite adapter.
* [11 — Fix the second-round review findings in the Stripe crates](tickets/11-payments-recheck-fixes.md) - Close findings R-M1, R-M2, R-M3, R-L1–R-L3 and the notes of the second-round payments review.
