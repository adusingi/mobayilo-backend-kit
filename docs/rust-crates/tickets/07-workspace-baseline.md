---
type: Ticket
title: "07 — Workspace baseline: dependencies, lints, licence, public-repo hygiene"
description: Make the imported workspace pass every mechanical gate before feature work starts.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["01"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T20:02:26+09:00" }
---

# 07 — Workspace baseline: dependencies, lints, licence, public-repo hygiene

Part of [the map](../map.md). Ticket 01 imported the crates unchanged and recorded what fails. This ticket makes the mechanical gates pass with no change of behaviour. Tickets 02 and 03 start after it.

## Scope

- **Dependencies.** Move shared versions to `[workspace.dependencies]`. Replace the yanked and vulnerable pins (serde 1.0.229, serde_json 1.0.154, url 2.5.8, libsqlite3-sys 0.37.0, pin-project-lite 0.2.17) with current fixed releases. Use caret requirements with the committed `Cargo.lock` (a library must not force exact pins on its consumers). `cargo audit` clean.
- **cargo deny.** Add `deny.toml`: advisories deny; licences allow-list (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0, Zlib, CC0-1.0, MPL-2.0 only if a dependency needs it — list what you add and why); bans: warn on duplicate versions; sources: crates.io only.
- **Licence.** `license = "MIT"` in `[workspace.package]`, inherited by every crate (the npm packages of this repository are MIT). Do not add a LICENSE file: the owner decides that.
- **Lints.** `cargo clippy --all-targets -- -D warnings` passes for native, and for wasm32 on the crates that build there. Write real documentation for every public item (no blanket `allow(missing_docs)`). In tests and examples, `unwrap`/`expect` may be allowed with one `#![allow]` per test file and a reason. Fix the unused `hook` parameter and the `chunks_exact` lint in `examples/passwordless-sqlite`: first find out what `hook` was for and say so in the report.
- **Files under 300 lines.** Split the 10 long files along clear responsibilities (hard limit 500). Public API and behaviour stay the same; tests must pass unchanged except for import paths.
- **Public-repo hygiene (map D7).** Replace product names in tests, fixtures and examples (`mobayilo_application`, `mobayilo_calling_500` and others) with neutral ones (`example_app`, `credit_pack_500`). No absolute local paths anywhere.
- **Toolchain.** `rust-toolchain.toml` and `rust-version` in the workspace; state the MSRV.
- Out of scope: the mail endpoint, the attempt limit, the wasm build of passwordless-auth, READMEs (tickets 02, 03, 05).

## Done when

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test -p mail-delivery --features native`, `cargo audit`, `cargo deny check` all pass
- [ ] The same number of tests passes as in ticket 01 (45 + 5), none removed or weakened
- [ ] No source file over 300 lines, or each exception is listed with its reason
- [ ] `crates/PROVENANCE.md` notes that the files now differ from the imported hashes and names the import commit (`a2f0818`) as the reference
- [ ] `## Outcome` written
