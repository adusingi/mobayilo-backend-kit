---
type: Part
title: "module cli-base::builtin"
description: "The commands that every program has."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::builtin`

# module `cli-base::builtin`

- Kind: module
- Code: [`crates/cli-base/src/builtin/mod.rs`](../../../../crates/cli-base/src/builtin/mod.rs)

## What it does

> The commands that every program has.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](app.md) · approximate · `use` line, and 5 relations of parts inside · [`crates/cli-base/src/builtin/mod.rs:11`](../../../../crates/cli-base/src/builtin/mod.rs#L11)
- [module `cli-base::client`](client.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/builtin/probe.rs:6`](../../../../crates/cli-base/src/builtin/probe.rs#L6)
- [module `cli-base::entry`](entry.md) · approximate · `use` line, and 5 relations of parts inside · [`crates/cli-base/src/builtin/mod.rs:12`](../../../../crates/cli-base/src/builtin/mod.rs#L12)
- [module `cli-base::error`](error.md) · approximate · 6 relations of parts inside · [`crates/cli-base/src/builtin/commands.rs:9`](../../../../crates/cli-base/src/builtin/commands.rs#L9)
- [module `cli-base::output`](output.md) · approximate · 2 relations of parts inside · [`crates/cli-base/src/builtin/commands.rs:10`](../../../../crates/cli-base/src/builtin/commands.rs#L10)
- [module `cli-base::plain`](plain.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/builtin/probe.rs:8`](../../../../crates/cli-base/src/builtin/probe.rs#L8)
- [module `cli-base::program`](program.md) · approximate · 2 relations of parts inside · [`crates/cli-base/src/builtin/commands.rs:11`](../../../../crates/cli-base/src/builtin/commands.rs#L11)
- [module `cli-base::session`](session.md) · approximate · 4 relations of parts inside · [`crates/cli-base/src/builtin/doctor.rs:9`](../../../../crates/cli-base/src/builtin/doctor.rs#L9)
- [module `cli-base::token`](token.md) · approximate · 4 relations of parts inside · [`crates/cli-base/src/builtin/doctor.rs:10`](../../../../crates/cli-base/src/builtin/doctor.rs#L10)

Indirect: 7 more parts, through the parts above.

## Used by

- [module `cli-base::program`](program.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/cli-base/src/program.rs:10`](../../../../crates/cli-base/src/program.rs#L10)

Indirect: 4 more parts, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 7 parts inside, 9 related parts outside and 36 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `cli-base::builtin::commands`](builtin/commands.md) · `commands`: the whole program in one call, for an agent. · uses 6, used by 1
- [module `cli-base::builtin::completion`](builtin/completion.md) · `completion`: the script that lets a shell complete the commands. · uses 5, used by 1
- [module `cli-base::builtin::doctor`](builtin/doctor.md) · `doctor`: the checks, with a command to repair each failure. · uses 6, used by 0
- [module `cli-base::builtin::login`](builtin/login.md) · `login` and `logout`: the token in the keychain. · uses 6, used by 0
- [module `cli-base::builtin::status`](builtin/status.md) · `status`: the facts, with no judgement. · uses 6, used by 0

### Row 2

- [module `cli-base::builtin::form`](builtin/form.md) · How a command and its arguments are written, for an agent that reads `commands --json`. · uses 0, used by 1
- [module `cli-base::builtin::probe`](builtin/probe.md) · What `login`, `status` and `doctor` find out about the server and the token. · uses 5, used by 3
