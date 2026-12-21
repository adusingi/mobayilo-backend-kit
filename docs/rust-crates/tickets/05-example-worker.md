---
type: Ticket
title: "05 — Example Worker and measurements"
description: One example Worker that uses all crates together, with CPU time and Wasm size recorded.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["04"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T08:44:23+09:00" }
---

# 05 — Example Worker and measurements

Part of [the map](../map.md).

## Scope

- `examples/worker-starter`: sign-in by magic link and code, a session, one protected page, mail through Mailpit locally. It is the integration test and the copy-ready start for a new product.
- Measure CPU time per request under `wrangler dev` and the Wasm size; record both in each crate README.
- CI: fmt, clippy (native and wasm32), tests, audit, deny, the example build.

## Done when

- [x] The example runs locally end to end with Mailpit
- [x] Measurements recorded; CI green — measurements are local (Wasm size, crate work on V8, whole request under `wrangler dev`); CPU time on a deployed Worker is still open. The first CI run on GitHub passed all three jobs on 2026-12-22.

## Outcome

Worker of 2026-12-22, branch `feat/example-worker`. Status stays `open`: CI has not run on
GitHub yet, and the CPU time on a deployed Worker is not measured.

### What exists

- `examples/worker-starter`: a Rust Worker (`worker` 0.9.0, `worker-build` 0.9.0, wrangler
  4.176.2 pinned in its `package.json`) with D1, sign-in by code and by link (confirm page
  `GET` + `POST` with the nonce cookie, same-origin checks, pending cookie, `__Host-session`),
  `/account`, sign-out, sign-out everywhere and a cron prune. Mail through `mail-delivery`
  with `fetch`; Mailpit when `APP_DEPLOYMENT=development` and `MAILPIT_ENABLED=true`;
  ZeptoMail with a token; 503 and nothing stored when no provider is set. It is its own
  Cargo workspace (root `exclude`) with its own `Cargo.lock`. Every file under 300 lines.
- The migration is `sql::SCHEMA`; a `const` assertion fails the build when they differ.
- `scripts/e2e.sh`: 38 checks under `wrangler dev --local-protocol https` with Mailpit
  v1.31.4 (no stub). All passed.
- `examples/sign-in-bench` (workspace member): times the crate work of each route, natively
  and as `wasm32-wasip1` on Node.js's V8.
- `.github/workflows/ci.yml`: jobs `crates` (fmt, clippy native and wasm32, tests),
  `supply-chain` (audit, deny for the workspace and the example) and `worker` (fmt, clippy
  wasm32, `wrangler deploy --dry-run`, Wasm size). Actions pinned by commit;
  `permissions: contents: read`.

### Measurements (local, 2026-12-22)

Worker Wasm 678 316 B raw, 245 097 B gzip -9 (upload 253.51 KiB gzip). Per crate on top of a
`worker` baseline: passwordless-auth +16 KB gzip, mail-delivery +43 KB, passwordless-email
+85 KB. Crate work per route as Wasm on V8: 0.3–12.5 µs (`POST /sign-in` the largest).
`wrangler dev` wall time per request 2–4 ms (D1 and proxy included); start-up 3.8 ms.
Details and limits: `examples/worker-starter/README.md`, "Measurements".

### Where the documentation was wrong or hard to follow

1. passwordless-auth steps 7 and 8 say "the real method"; with the `worker` crate
   `req.method()` turns an unknown method into `GET`. The README now says
   `req.inner().method()`.
2. passwordless-auth step 5 asks for a link-only email, but `passwordless-email` renders only
   an email with a code. The Worker writes its own link-only text; the README now says so.
   A link-only template in `passwordless-email` is open work.
3. `passwordless-email` accepts only an `https` link, and the `__Host-` cookies need
   `Secure`: local development needs `wrangler dev --local-protocol https`.
4. D1 returns a BLOB as an array of numbers; `Vec<u8>` with `serde` reads it (now in the
   README).
5. `deny.toml` says that any unmaintained advisory fails; cargo-deny 0.22.3 does not check
   transitive crates for `unmaintained` by default. `worker` 0.9.0 depends on `chrono`
   (RUSTSEC-2026-0543, unmaintained); `cargo audit` warns, `cargo deny` passes. With
   `unmaintained = "all"` the example fails and the workspace passes. Decision for the CTO.
6. No step was impossible or dangerous as documented. The mail-delivery Worker snippet ran
   unchanged.

### Left

CI run on GitHub; CPU time on a deployed Worker; the ZeptoMail path end to end (no real token is used here); a README for `passwordless-email`; the size
of `passwordless-email` (its `url` dependency); the e2e script in CI (needs Mailpit).
