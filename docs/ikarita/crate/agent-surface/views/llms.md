---
type: Part
title: "module agent-surface::views::llms"
description: "`llms.txt`: a plain-text guide for agents (llmstxt.org layout: H1, blockquote summary, details, H2 link lists), generated from the registry so that a new tool appears by itself."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::views`](../views.md) › module `agent-surface::views::llms`

# module `agent-surface::views::llms`

- Kind: module
- Code: [`crates/agent-surface/src/views/llms.rs`](../../../../../crates/agent-surface/src/views/llms.rs)

## What it does

> `llms.txt`: a plain-text guide for agents (llmstxt.org layout: H1,
> blockquote summary, details, H2 link lists), generated from the
> registry so that a new tool appears by itself.
>
> Every command line is safe shell: each word that holds registry text or
> the origin is single-quoted ([`shell_word`]), and path values are
> percent-encoded (`text::path_segment`). The token header stays in double
> quotes, so that the shell reads the token variable.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/views/llms.rs:12`](../../../../../crates/agent-surface/src/views/llms.rs#L12)
- [module `agent-surface::http`](../http.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:13`](../../../../../crates/agent-surface/src/views/llms.rs#L13)
- [module `agent-surface::mcp`](../mcp.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:14`](../../../../../crates/agent-surface/src/views/llms.rs#L14)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:15`](../../../../../crates/agent-surface/src/views/llms.rs#L15)
- [module `agent-surface::rest`](../rest.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:16`](../../../../../crates/agent-surface/src/views/llms.rs#L16)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:17`](../../../../../crates/agent-surface/src/views/llms.rs#L17)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:18`](../../../../../crates/agent-surface/src/views/llms.rs#L18)
- [module `agent-surface::views::card`](card.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:19`](../../../../../crates/agent-surface/src/views/llms.rs#L19)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.
