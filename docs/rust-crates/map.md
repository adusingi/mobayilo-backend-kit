---
type: Map
title: "Map: shared Rust crates"
description: Why and how the shared backend crates are built, verified and published, with decisions, quality gates and ticket order.
tags: [rust, crates, cloudflare-workers, auth, mail, open-source]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Map: shared Rust crates

## Thesis

An audit on 2026-12-21 found the same backend functions written many times across the
owner's projects: 8 Rust ZeptoMail senders, 6 magic-link implementations, 3 copies of the
agent surface (MCP, UTCP, A2A card). The cause: shared code had no home that a project can
depend on. This repository is that home. It is open source: the backend counterpart of the
design system for the frontend.

## Decisions (owner, 2026-12-21)

- **D1 Home.** Shared Rust crates live in `crates/` of the dedicated public repository `adusingi/mobayilo-backend-kit`. Projects pin them by git tag. (Changed by the owner on 2026-12-22. The first choice was the `design-system` repository; a dedicated repository keeps one licence, one language and a neutral home for other users. No dedicated website yet: the READMEs, plus one "Backend" page on the design-system site that links here.)
- **D2 Stack rule.** Rust; ZeptoMail HTTP API at `https://api.zeptomail.com/v1.1/email` (configurable); Mailpit over HTTP in development; never SMTP; no Resend; no WorkOS.
- **D3 Sign-in.** Magic link with a 6-digit code, always. The code: 10 minutes, 5 attempts, single use, bound to the browser that asked, stored only as a keyed digest.
- **D4 Google sign-in.** An optional shared crate, later. Shown only when `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` are set. Not in the first release.
- **D5 Reuse, do not re-write.** Start from the software-factory crates (written 2026-11-04 to 2026-11-10) and from the best existing project code. Improve the shared copy; never add a new copy.
- **D6 Acceptance.** Workers re-test and repair; the CTO session reviews; the owner accepts or rejects each crate on the CTO report.
- **D7 Open source.** The crates and their documentation pages are public. No secrets, no customer data, no product names in the crates.

## Quality gates (every crate, before the owner is asked to accept it)

- **Security:** no secret in logs or `Debug`; tokens stored only as hashes; constant-time compare with `subtle`; standard crypto crates only; atomic single-use consume; limits fail closed; `unsafe_code = forbid`; `cargo audit` and `cargo deny` clean; a review by a fresh agent that did not write the code.
- **Performance:** CPU time per call measured on a Worker against the 10 ms free-plan limit; Wasm size recorded in the crate README; no blocking calls.
- **Easy to integrate:** pure core with no I/O; small ports (Sql, Http, Mail, Clock) with D1, SQLite and fetch adapters; a README with a short "use it" example; a test kit with fakes; version tags and a CHANGELOG; an example Worker in CI.
- **Quality:** `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (native and wasm32; `worker-host` on wasm32 with all features and with each one alone); tests, and for `worker-host` also `examples/agent-worker/scripts/e2e.py` on the local Workers runtime; files under 300 lines; documentation on every public item.

## Order of work

```
01 import ── 07 baseline ──┬── 02 mail-delivery ──────────┐
                           └── 03 passwordless-auth ──────┴── 04 security review ── 05 example Worker ── 06 site pages
```

Release 0.2.0:

```
15 agent-surface ─┐
16 api-tokens ────┤
17 rate-limit ────┼── 19 review and release
18 mail gaps ─────┘
```

Release 0.3.0: ticket 20, from the needs of the first consumer.

Release 0.4.0: ticket 21, forms with spam protection.

Release 0.5.0: tickets 22 to 24, a checkbox in `forms` and the crate `newsletter`.

Release 0.6.0: ticket 25, A2A messages in `agent-surface`.

Release 0.7.0: tickets 26 to 31. One tool registry also gives the command line, and the connections of a Worker exist once.

```
26 cli-base ── 27 agent-cli ───────────┐
28 worker-host ────────────────────────┼── 31 review and release
29 token permissions ── 30 agent-activity ┘
```

Decision of the owner, 2027-01-01: the kit can have **connection crates** (`worker-host`, `cli-base`,
`agent-cli`). They do I/O, they are separate, and a logic crate never depends on one.

Later maps or tickets (not opened yet): Worker ports; the optional Google crate; the
move of the existing projects to `agent-surface`. The first consumer is Inkoranyamuga
(adusingi/inkoranyamuga#1).

## Ways of working

- The CTO session plans, writes tickets, reviews every diff, runs the gates and merges. Workers (Opus 5.6, medium effort) do one ticket each.
- One feature branch per ticket, local commits, no push. Nothing is pushed and no product repository changes without the owner's approval.
- Sources in software-factory are read-only. Record the source commit and file hashes of everything imported.

## Notes

- This bundle follows OKF v0.3. The map is `type: Map`. Tickets are `type: Ticket` with `x-wayfinder-type`, `x-wayfinder-status` and `x-wayfinder-blocked-by` in the frontmatter.
