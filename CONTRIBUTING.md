---
type: Guide
title: "Contributing"
description: The rules for a change to mobayilo-backend-kit.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:55:00+09:00" }
---

# Contributing

Thank you for your help. These rules keep the crates safe to use.

- **One copy.** Improve the crate. Do not add a second way to do the same thing.
- **Test first.** A fix or a feature comes with a test that fails without it.
- **Logic only.** A crate has no database, HTTP or runtime dependency in its default features, and it builds for `wasm32-unknown-unknown`.
- **Connection crates are the exception.** `cli-base` is one: it uses the terminal, HTTP and the keychain. `worker-host` is another one: it uses the Cloudflare Workers runtime, and it also compiles natively, so that the workspace checks cover it. Its test on the local runtime is `python3 examples/agent-worker/scripts/e2e.py`. Such a crate is separate, its README says what it is connected to, and it can be for one platform only. A logic crate never depends on a connection crate.
- **Secrets.** No secret, token, email address or bound SQL value in `Debug` output or in an error. Compare secrets with `subtle`. Use standard crypto crates only. No `unsafe`.
- **Small files.** Keep a file under 300 lines. Document every public item.
- **No product names** and no local paths in code or documents.
- **All checks pass.** Run the commands in the section "Checks" of the [README](README.md).

A change to sign-in or payment logic needs a review by a person who did not write it.
