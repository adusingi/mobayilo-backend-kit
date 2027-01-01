---
type: Provenance
title: "Provenance of the imported Rust crates"
description: Source workspace, commit and SHA-256 of every file imported into crates/ and examples/ from the software-factory crate lines, with the changes made after the import, and the source commits of agent-surface.
tags: [rust, crates, provenance]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T17:18:00+09:00" }
---

# Provenance of the imported Rust crates

Ticket: [01 — Import the software-factory crates](../docs/rust-crates/tickets/01-import-factory-crates.md).

The files came from three local software-factory workspaces. Each was read at a fixed
commit with `git archive <commit> <paths>`. The workspaces were not changed. The import
commit in this repository holds the files byte for byte as listed below.

| Line | Commit | Crates |
| --- | --- | --- |
| SHARED-SUBSCRIPTION-001 | `fda84bb00db273b72aed72241071473066e4b3c9` | `passwordless-email`, `stripe-protocol`, `topup-payments`, `subscription-payments` |
| SHARED-AUTH-001 | `f0f07d63b6271309eef05a1f7e2a54fd766e415b` | `passwordless-auth`, `examples/passwordless-sqlite` |
| SHARED-MAIL-001 | `84f9b826d4479e6a09f716120405d26de5a1b754` | `mail-delivery` |

The AUTH and MAIL lines also carry `stripe-protocol` and `subscription-payments` with an
older `src/lib.rs` and `tests/public_contract.rs`. The `fda84bb` copy is the one imported.
`passwordless-email` and `topup-payments` are the same in all three lines.

## Files and SHA-256 at import

### SHARED-SUBSCRIPTION-001 at `fda84bb`

| File | SHA-256 |
| --- | --- |
| `crates/passwordless-email/Cargo.toml` | `074153df8062a35ad2ae3ffd837f3f42149fa310772965009633ea4e40a07dd4` |
| `crates/passwordless-email/src/lib.rs` | `97e7fb24268c8c0ce63c00acc8d80978ce7cddc691cd344d5fe577db60062a0a` |
| `crates/passwordless-email/tests/public_render.rs` | `f7a0eac82ddb92fa9eed529350d1a98a408133fd67c4c9ccf7f657238f85039b` |
| `crates/stripe-protocol/Cargo.toml` | `d13ad274d8d3f552d81ed6d0fb94727eb863384853a0405303ff4896950a2fcf` |
| `crates/stripe-protocol/src/lib.rs` | `904be35db5ef8db1f0ef170b383e8de063cedac4e706b0d5995a9b6cea9661ec` |
| `crates/stripe-protocol/tests/public_contract.rs` | `08e41673942b47ca2c86581bf87f3cb10642bd7898e6aba09390a7427879f1a4` |
| `crates/subscription-payments/Cargo.toml` | `d74003666c2a2317113aab221581a6ffcbe7248dbabce99841238ac88023acd7` |
| `crates/subscription-payments/examples/subscription_decision_driver.rs` | `f994d91c366264f65bc78ad10efe81fc1955a2665580b65507bf712d9e1adf5d` |
| `crates/subscription-payments/src/lib.rs` | `744685fe557da8206f03a273deaf6a7da895839653611e91835a2995e1590dc8` |
| `crates/subscription-payments/tests/public_contract.rs` | `582a6b22630ad16c40a0c14c17d42a33db7b06acf12db62d56351244251ad1b3` |
| `crates/topup-payments/Cargo.toml` | `929ea4899a41bb911a36efbb46115fab77779fa97f863723306eee2f8931e6b7` |
| `crates/topup-payments/examples/sqlite_fixture_generator.rs` | `13585ec5c0cfeb2c5b6eaaa2bb6833e1445a5de0a2203f3bd036466e9c78226f` |
| `crates/topup-payments/src/lib.rs` | `eb1428d963eeee57e6253858be35433e18d3f4e3cddaaa9a204c785ca7df984b` |
| `crates/topup-payments/tests/public_contract.rs` | `53798ad24221c4d0c633b1f1e3d045dd2076fb25cc12572f30c754e959d1148b` |

### SHARED-AUTH-001 at `f0f07d6`

| File | SHA-256 |
| --- | --- |
| `crates/passwordless-auth/Cargo.toml` | `a837110c6cd74c13fab42f593098c325ac636400b6b330738449583d82e6fecc` |
| `crates/passwordless-auth/src/lib.rs` | `58520ad81ba48c065270811b80ac1c5dd1869a44b41ff80fd15bb37eab929e0e` |
| `examples/passwordless-sqlite/Cargo.toml` | `d466f18c1016eb4f2267148c9e9a7ee45e9c90c3ff2997aa0feb8fdc6c9fbc12` |
| `examples/passwordless-sqlite/src/lib.rs` | `92a178580efa858d71f34542409efb495ad6f4d639bd7929e95908ed90427b22` |

### SHARED-MAIL-001 at `84f9b82`

| File | SHA-256 |
| --- | --- |
| `crates/mail-delivery/Cargo.toml` | `f61f221bfd7a3aceb6b5f5e630ac1f3c550c0c23d177860cee12dfcf33c41b53` |
| `crates/mail-delivery/src/lib.rs` | `c72aa6f7ea1d0aaee5c6fc34728dabffc253b1df60a84abac54d24739823908d` |
| `crates/mail-delivery/src/native.rs` | `76ddac44acf7952eb49d1f457bc6615223c0adb0329a0e8fac1ffcc42fbb89f7` |
| `crates/mail-delivery/tests/fixtures/zoho_tls_peer.py` | `61f3339c9e78b1a32224a3251914ee6371864f3c71942289d3eb0d3240ba2d46` |
| `crates/mail-delivery/tests/rendered_message.rs` | `03af7d2c82d7b57a382939f12ae5e9c204c6d6641e28b5b3105b1a734350a4b3` |

## Changes after the import

Each member manifest gets three lines at the end, so that the workspace lints apply:

```toml

[lints]
workspace = true
```

No other imported file changed. The manifests now have these SHA-256:

| File | SHA-256 |
| --- | --- |
| `crates/mail-delivery/Cargo.toml` | `6047a95491a2e113848897fcce3715d05daee0c6d9dbc2b462c5bf59e6d5b8e6` |
| `crates/passwordless-auth/Cargo.toml` | `12eba162455f31e7b9f5cc520003d551511767f1da3a3c18d4614c1b90e10639` |
| `crates/passwordless-email/Cargo.toml` | `33c1eebc2032c3bbd8dbe579c3e6fdcddcedb4f05207241713e2427b3fd14b49` |
| `crates/stripe-protocol/Cargo.toml` | `3c3e0324a37758a309a3569bd3b5b02f01b6be51d394c7b9108c77f795db36ec` |
| `crates/subscription-payments/Cargo.toml` | `138e8a2a2d9791973592b489c2a3cdb0e3e1812a372e46a25bbbb8cdc5239af0` |
| `crates/topup-payments/Cargo.toml` | `dca840a1ff2721247fd3d7afacb7015592d329e3c9f3936a7fa35a99cba17001` |
| `examples/passwordless-sqlite/Cargo.toml` | `5ed1b4934e5757b356c8d70a4e66c4799d7eb25f675715adc156184dd0d78763` |

`Cargo.lock` started from the `Cargo.lock` files of SHARED-MAIL-001 at `84f9b82` and
SHARED-AUTH-001 at `f0f07d6` (registry entries merged, then resolved by Cargo). A fresh
resolve fails, because the pinned `serde = "=1.0.229"` is yanked on crates.io.

## Changes after ticket 07

Ticket [07 — Workspace baseline](../docs/rust-crates/tickets/07-workspace-baseline.md)
changed most imported files: dependency versions, licence, documentation comments, file
splits along module lines, and neutral names in tests and examples. **The files now
differ from the hashes above.** The reference for the imported bytes is the import commit
`a2f0818` in this repository (`git show a2f0818:<path>`), and the tables above stay
valid for that commit. To see every change since the import:
`git diff a2f0818 -- crates examples`.

## Changes after ticket 18

Ticket [18 — Link-only email, reply-to and sender name](../docs/rust-crates/tickets/18-mail-gaps.md)
changed `passwordless-email` (new `render_link_only`; `src/lib.rs` split into
`src/check.rs` and `src/layout.rs`; new README, CHANGELOG and golden files) and
`mail-delivery` (reply-to and sender name). These are new work of this repository, not
imports: `git log -- crates/passwordless-email crates/mail-delivery` lists them.

## Written new after the import

`crates/api-tokens` and `examples/api-tokens-sqlite` (ticket
[16 — api-tokens](../docs/rust-crates/tickets/16-api-tokens.md)) copy no file. They are
written new, in the style of `passwordless-auth`. The design reuses ideas of the token
code of two private applications of the owner (read-only, not copied): a prefix for
secret scanners, a shape check before the lookup, only a SHA-256 digest stored, a display
hint, a throttled "last used" write. No file hash is recorded, because no file came
from a source.

Ticket [29 — permissions on a token](../docs/rust-crates/tickets/29-token-permissions.md)
added the permissions, also written new. The idea of a limit on a token comes from one
private application of the owner (read, not changed, not copied). It has two fixed names,
and the second includes the first. Here the product chooses the names, and no name includes
another.

## Written in this repository

`crates/rate-limit` was not imported. Ticket
[17 — rate-limit](../docs/rust-crates/tickets/17-rate-limit.md) wrote it here. Its
`ClientKey` replaces the function `client` of `examples/worker-starter/src/http.rs` at
commit `18c68c5` (IPv6 cut to /64, one shared client without the header); the crate adds IPv4
inside IPv6, canonical IPv6 text, a length bound and the `client:` prefix. The binding
adapter of its README follows the rate-limiter adapters of two of the owner's Worker
projects, which are not public; no file was copied.

## agent-surface (ticket 15)

Ticket: [15 — agent-surface](../docs/rust-crates/tickets/15-agent-surface.md). Three
copies of the agent surface exist in private projects of the owner. They were read at a
fixed commit and not changed. The crate is not a byte-for-byte copy: the code was lifted
from the most recent copy and made generic (no product type, the registry as a value).

| Copy | Commit | Files read |
| --- | --- | --- |
| Most recent (a private project of the owner), the source | `da904dcc4cec28c0018c9fcea581fbe2ee364ec5` | the tool-registry crate (`def`, `error`, `rest`, `openapi`, `schema`, `agents/*`, tests `drift`, `registry`, `agent_docs`); the Worker `mcp/*` (`mod`, `era`, `rpc`, `methods`), `api.rs`, `agents.rs`, tests `mcp_protocol`, `mcp_auth`, `agent_drift` |
| Older (a private project of the owner) | `9515531d555e3fa4ae1eb25a925dd104e949bad0` | the registry, `mcp/*` with `usage.rs`, `metrics`, `agents/drift.rs`, `scripts/agent-smoke` |
| Third (a private project of the owner) | `0c6f51bb4ab9859220f6e3644a09de3916567382` | `mcp/mod.rs`, `mcp/methods.rs` (legacy revisions only; nothing taken) |

Taken from the older copy because the recent one lost it: the client name of
`initialize` and of a modern `tools/call` in the usage report, and the idea of smoke
tests with the official clients (now `crates/agent-surface/conformance/`).

## cli-base (ticket 26)

Ticket: [26 — cli-base](../docs/rust-crates/tickets/26-cli-base.md). The crate is written
new. It learned from two command lines of the owner, which are not public. They were read
and not changed.

- From the first one: the plain text functions (`src/plain.rs`) with their tests, almost as
  they were; the list of exit codes; one keychain entry for each server; the check of the
  server address; the client that reads the `success` envelope.
- From the second one, which has the same ideas: nothing more was taken.
- New here: the computer as one value, so that a test runs the whole program; the rule for
  the token of the variable; the mask for a token in an error; no redirect, the size limit
  and the limit for the whole time; JSON with no dangerous character; tables with display
  width; `doctor`, `commands` and `completion`; the check of all commands.

## agent-cli (ticket 27)

Ticket: [27 — agent-cli](../docs/rust-crates/tickets/27-agent-cli.md). The crate is written
new. It learned from the same two command lines as `cli-base`, which are not public. They were
read and not changed, and no file was copied.

- From the first one: a table with what a terminal needs besides the registry (words, positional
  fields, other names, examples), the `--clear-<name>` flag, and a view that follows the shape of
  the answer.
- From the second one: the flags from the input schema, flags that repeat, and fixed choices.
- New here: the request of `agent-surface` in the place of an own copy; defaults that are shown and
  not sent; schemas behind `$ref` and `oneOf`; the exact command for the next page with each value
  as one shell word; the names of the commands in the help; no command for a tool with a mistake;
  the check of all of it.

## worker-host (ticket 28)

Ticket: [28 — worker-host](../docs/rust-crates/tickets/28-worker-host.md). Most of the crate
was in this repository before, as text in the READMEs and as code in
`examples/worker-starter`. It also learned from the Worker of a product of the owner that uses
this repository, which is not public. It was read at commit `09b0a2d` and not changed, and no file was copied.

- From `examples/worker-starter`: the statements on D1, the counter with "a count failed", and
  the send with its time limit.
- From the README of `agent-surface`: the decision about the caller.
- From the product: one trait for the statements of all crates, the number of changed rows,
  and "last used" in `wait_until`.
- New here: the refusal of an integer that would be rounded, the limit of a body while it is
  read, the checked origin, an error with no text of the database, and the tests on the local
  Workers runtime.

## agent-activity (ticket 30)

Ticket: [30 — agent-activity](../docs/rust-crates/tickets/30-agent-activity.md). The crate is
written new, and no file was copied. No product of the owner keeps such a record today. The
form of the SQL contract (constants, builders, no `Debug` on values) is the one of `api-tokens`
and `newsletter` in this repository.

## Not imported

- `crates/google-signin` (map decision D4).
- `docs/AUTHENTICATION.md` and `docs/MAIL-DELIVERY.md`. Both hold absolute paths of the
  owner's machine and notes of the factory process (worker, root, handoff), and
  `AUTHENTICATION.md` also documents `google-signin`. A byte-for-byte copy is not
  possible without this content, so the documents stay in the source workspaces.
- The source `rust-toolchain.toml` (`channel = "1.99.1"`) and the source root `Cargo.toml`.
