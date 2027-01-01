---
type: Part
title: "module cli-base::plain"
description: "Text of other people as plain text for a terminal: no control character, no direction mark and no invisible character, and one line stays one line."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::plain`

# module `cli-base::plain`

- Kind: module
- Code: [`crates/cli-base/src/plain.rs`](../../../../crates/cli-base/src/plain.rs)

## What it does

> Text of other people as plain text for a terminal: no control character,
> no direction mark and no invisible character, and one line stays one line.
>
> [`Output`](crate::Output) uses these functions for all text for people.
> In the data of `--json` the value stays, and such characters are written
> as `\uXXXX`.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `agent-cli`](../agent-cli.md) · approximate · 2 relations of parts inside · [`crates/agent-cli/src/scan.rs:6`](../../../../crates/agent-cli/src/scan.rs#L6)
- [module `cli-base::answer`](answer.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/answer.rs:7`](../../../../crates/cli-base/src/answer.rs#L7)
- [module `cli-base::builtin`](builtin.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/builtin/probe.rs:8`](../../../../crates/cli-base/src/builtin/probe.rs#L8)
- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/error.rs:5`](../../../../crates/cli-base/src/error.rs#L5)
- [module `cli-base::output`](output.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/output.rs:13`](../../../../crates/cli-base/src/output.rs#L13)
- [module `cli-base::session`](session.md) · approximate · path in the code · [`crates/cli-base/src/session.rs:170`](../../../../crates/cli-base/src/session.rs#L170)
- [module `cli-base::shell`](shell.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/shell.rs:3`](../../../../crates/cli-base/src/shell.rs#L3)
- [module `cli-base::table`](table.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/table.rs:6`](../../../../crates/cli-base/src/table.rs#L6)
- [module `cli-base::token`](token.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/token.rs:5`](../../../../crates/cli-base/src/token.rs#L5)
- [module `cli-base::usage`](usage.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/usage.rs:12`](../../../../crates/cli-base/src/usage.rs#L12)

Indirect: 9 more parts, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.
