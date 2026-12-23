---
type: Part
title: "module agent-surface::testkit"
description: "A check of any registry, for the product's own tests (feature `testkit`)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::testkit`

# module `agent-surface::testkit`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/mod.rs`](../../../../crates/agent-surface/src/testkit/mod.rs)

## What it does

> A check of any registry, for the product's own tests (feature `testkit`).
>
> ```ignore
> #[test]
> fn the_registry_has_no_drift() {
>     agent_surface::testkit::check(&REGISTRY).unwrap();
> }
> ```

## Entry points and pages

None.

## Uses

- [module `agent-surface::a2a`](a2a.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/testkit/a2a.rs:12`](../../../../crates/agent-surface/src/testkit/a2a.rs#L12)
- [module `agent-surface::binding`](binding.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/outputs.rs:7`](../../../../crates/agent-surface/src/testkit/outputs.rs#L7)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line, and 4 relations of parts inside · [`crates/agent-surface/src/testkit/mod.rs:26`](../../../../crates/agent-surface/src/testkit/mod.rs#L26)
- [module `agent-surface::rest`](rest.md) · approximate · 4 relations of parts inside · [`crates/agent-surface/src/testkit/llms.rs:7`](../../../../crates/agent-surface/src/testkit/llms.rs#L7)
- [module `agent-surface::rpc`](rpc.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/testkit/a2a.rs:14`](../../../../crates/agent-surface/src/testkit/a2a.rs#L14)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line, and 4 relations of parts inside · [`crates/agent-surface/src/testkit/mod.rs:27`](../../../../crates/agent-surface/src/testkit/mod.rs#L27)
- [module `agent-surface::views`](views.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/a2a.rs:16`](../../../../crates/agent-surface/src/testkit/a2a.rs#L16)

Indirect: 5 more parts, through the parts above.

## Used by

None.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 6 parts inside, 7 related parts outside and 23 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::testkit::a2a`](testkit/a2a.md) · The A2A view against the registry: the card lists the endpoint, the `skill-call` extension holds the MCP input schema of every skill, and every example (of the card and of `llms.txt`) is read by the code of the endpoint as a call of its tool with the example input. · uses 7, used by 0
- [module `agent-surface::testkit::paths`](testkit/paths.md) · The check of `Paths`: every endpoint and document has its own path, and none of them hides the REST route of a tool (`Registry::handle` serves the endpoints and documents before the REST routes). · uses 2, used by 0

### Row 2

- [module `agent-surface::testkit::llms`](testkit/llms.md) · The `curl` line of `llms.txt`, sent through the router: it must give back the tool's example input. · uses 4, used by 1
- [module `agent-surface::testkit::views`](testkit/views.md) · Drift between the views: every view lists the registry's tools, in the same order, with the same input schema and the same token rule. · uses 4, used by 3

### Row 3

- [module `agent-surface::testkit::outputs`](testkit/outputs.md) · The output side of one tool in every view, and the UTCP call template against the REST binding: the parts that the input checks of `super::views` do not reach. · uses 4, used by 1
- [module `agent-surface::testkit::schemas`](testkit/schemas.md) · Schema rules: self-contained object schemas, every `$ref` resolves, and a resolver so that schemas from different documents compare. · uses 2, used by 2
