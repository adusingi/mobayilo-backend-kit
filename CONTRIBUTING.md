---
type: Guide
title: "Contributing"
description: The rules for a change to mobayilo-backend-kit.
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-22T07:53:20+09:00" }
---

# Contributing

Thank you for your help. These rules keep the crates safe to use.

- **One copy.** Improve the crate. Do not add a second way to do the same thing.
- **Test first.** A fix or a feature comes with a test that fails without it.
- **Logic only.** A crate has no database, HTTP or runtime dependency in its default features, and it builds for `wasm32-unknown-unknown`.
- **Secrets.** No secret, token, email address or bound SQL value in `Debug` output or in an error. Compare secrets with `subtle`. Use standard crypto crates only. No `unsafe`.
- **Small files.** Keep a file under 300 lines. Document every public item.
- **No product names** and no local paths in code or documents.
- **All checks pass.** Run the commands in the section "Checks" of the [README](README.md).

A change to sign-in or payment logic needs a review by a person who did not write it.
