---
type: Part
title: "module worker-host::d1::statement"
description: "A statement with parameters, and the statements of the logic crates."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `worker-host`](../../worker-host.md) › [module `worker-host::d1`](../d1.md) › module `worker-host::d1::statement`

# module `worker-host::d1::statement`

- Kind: module
- Code: [`crates/worker-host/src/d1/statement.rs`](../../../../../crates/worker-host/src/d1/statement.rs)

## What it does

> A statement with parameters, and the statements of the logic crates.

## Entry points and pages

None.

## Uses

- [crate `api-tokens`](../../api-tokens.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:70`](../../../../../crates/worker-host/src/d1/statement.rs#L70)
- [crate `forms`](../../forms.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:81`](../../../../../crates/worker-host/src/d1/statement.rs#L81)
- [crate `newsletter`](../../newsletter.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:92`](../../../../../crates/worker-host/src/d1/statement.rs#L92)
- [crate `passwordless-auth`](../../passwordless-auth.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:104`](../../../../../crates/worker-host/src/d1/statement.rs#L104)
- [crate `stripe-protocol`](../../stripe-protocol.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:117`](../../../../../crates/worker-host/src/d1/statement.rs#L117)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens("crate api-tokens · library"):::outside
  crate__forms("crate forms · library"):::outside
  crate__newsletter("crate newsletter · library"):::outside
  crate__passwordless_auth("crate passwordless-auth · library"):::outside
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__worker_host__d1__statement["module statement"]:::this
  crate__worker_host__d1__statement -.-> crate__api_tokens
  crate__worker_host__d1__statement -.-> crate__forms
  crate__worker_host__d1__statement -.-> crate__newsletter
  crate__worker_host__d1__statement -.-> crate__passwordless_auth
  crate__worker_host__d1__statement -.-> crate__stripe_protocol
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 5 parts inside, 5 related parts outside and 5 relations.

```mermaid
flowchart TB
  crate__api_tokens("crate api-tokens · library"):::outside
  crate__forms("crate forms · library"):::outside
  crate__newsletter("crate newsletter · library"):::outside
  crate__passwordless_auth("crate passwordless-auth · library"):::outside
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  subgraph crate__worker_host__d1__statement ["module statement"]
    crate__worker_host__d1__statement__auth["module auth"]
    crate__worker_host__d1__statement__forms_Usql["module forms_sql"]
    crate__worker_host__d1__statement__newsletter_Usql["module newsletter_sql"]
    crate__worker_host__d1__statement__payments["module payments"]
    crate__worker_host__d1__statement__tokens["module tokens"]
  end
  crate__worker_host__d1__statement__auth -.-> crate__passwordless_auth
  crate__worker_host__d1__statement__forms_Usql -.-> crate__forms
  crate__worker_host__d1__statement__newsletter_Usql -.-> crate__newsletter
  crate__worker_host__d1__statement__payments -.-> crate__stripe_protocol
  crate__worker_host__d1__statement__tokens -.-> crate__api_tokens
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `worker-host::d1::statement::auth`](statement/auth.md) · No description yet. · uses 1, used by 0
- [module `worker-host::d1::statement::forms_sql`](statement/forms_sql.md) · No description yet. · uses 1, used by 0
- [module `worker-host::d1::statement::newsletter_sql`](statement/newsletter_sql.md) · No description yet. · uses 1, used by 0
- [module `worker-host::d1::statement::payments`](statement/payments.md) · `topup-payments` and `subscription-payments` share this type. · uses 1, used by 0
- [module `worker-host::d1::statement::tokens`](statement/tokens.md) · No description yet. · uses 1, used by 0
