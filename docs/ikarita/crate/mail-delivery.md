---
type: Part
title: "crate mail-delivery"
description: "Prepares one transactional email request for the ZeptoMail HTTP API or a loopback Mailpit, and classifies the response; optional native transport."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `mail-delivery`

# crate `mail-delivery`

- Kind: crate
- Output: library
- Code: [`crates/mail-delivery/src/lib.rs`](../../../crates/mail-delivery/src/lib.rs)
- Tags: `reqwest`

## What it does

The `description` in `Cargo.toml`: Prepares one transactional email request for the ZeptoMail HTTP API or a loopback Mailpit, and classifies the response; optional native transport.

The doc comment:

> Pure request preparation and response classification for one transactional email.
>
> The transport port is three steps: [`MailTransport::prepare`] builds a
> [`PreparedRequest`] (URL, headers, JSON body) without I/O, the host sends
> it with its own HTTP client, and [`PreparedRequest::classify`] turns the
> answer into a [`DeliveryOutcome`]. Providers: the ZeptoMail HTTP API and,
> for development, a loopback Mailpit over HTTP. Never SMTP.
>
> The default feature set has no async runtime or network client and
> compiles for `wasm32-unknown-unknown`, so a Cloudflare Worker sends with
> its own `fetch`. The optional `native` feature adds a reqwest adapter.
> Applications retain ownership of credentials, queues, expiry, retries,
> durable receipts, and all authentication policy.
>
> Modules: `endpoint` validates URLs, `message` validates content,
> `zeptomail` and `mailpit` build the provider requests, `request` holds the
> prepared request, `response` classifies answers, `transport` applies the
> selection rule, `mailbox` checks addresses, `display` holds the rule for
> display text ([`is_display_text`], [`clean_display_text`]) and checks the sender
> name and the subject.

## Entry points and pages

None.

## Uses

- [email service `ZeptoMail`](../outside-service/service-zeptomail.md) · approximate · address `api.zeptomail.com` · [`crates/mail-delivery/src/lib.rs:55`](../../../crates/mail-delivery/src/lib.rs#L55)

## Used by

- [crate `forms`](forms.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/forms/Cargo.toml:18`](../../../crates/forms/Cargo.toml#L18)
- [crate `newsletter`](newsletter.md) · exact · Cargo dependency, and 2 relations of parts inside · [`crates/newsletter/Cargo.toml:17`](../../../crates/newsletter/Cargo.toml#L17)
- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/worker-host/Cargo.toml:22`](../../../crates/worker-host/Cargo.toml#L22)

## Neighbours

```mermaid
flowchart TB
  crate__forms("crate forms · library")
  crate__mail_delivery("crate mail-delivery · library"):::this
  crate__newsletter("crate newsletter · library")
  crate__worker_host("crate worker-host · library")
  outside_service__service_zeptomail[/"email service ZeptoMail"/]
  crate__forms --> crate__mail_delivery
  crate__mail_delivery -.-> outside_service__service_zeptomail
  crate__newsletter --> crate__mail_delivery
  crate__worker_host --> crate__mail_delivery
  classDef this stroke-width:3px
```

## Inside

This part has 10 parts inside, 0 related parts outside and 8 relations.

```mermaid
flowchart TB
  subgraph crate__mail_delivery ["crate mail-delivery · library"]
    crate__mail_delivery__display["module display"]
    crate__mail_delivery__endpoint["module endpoint"]
    crate__mail_delivery__mailbox["module mailbox"]
    crate__mail_delivery__mailpit["module mailpit"]
    crate__mail_delivery__message["module message"]
    crate__mail_delivery__native["module native"]
    crate__mail_delivery__request["module request"]
    crate__mail_delivery__response["module response"]
    crate__mail_delivery__transport["module transport"]
    crate__mail_delivery__zeptomail["module zeptomail"]
  end
  crate__mail_delivery__mailpit -.-> crate__mail_delivery__endpoint
  crate__mail_delivery__mailpit -.-> crate__mail_delivery__request
  crate__mail_delivery__message -.-> crate__mail_delivery__display
  crate__mail_delivery__message -.-> crate__mail_delivery__mailbox
  crate__mail_delivery__request -.-> crate__mail_delivery__display
  crate__mail_delivery__request -.-> crate__mail_delivery__mailbox
  crate__mail_delivery__request -.-> crate__mail_delivery__response
  crate__mail_delivery__zeptomail -.-> crate__mail_delivery__request
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `mail-delivery::mailpit`](mail-delivery/mailpit.md) · Mailpit configuration and request body (development and tests only). · uses 2, used by 0
- [module `mail-delivery::message`](mail-delivery/message.md) · Private message content and its validation. · uses 2, used by 0
- [module `mail-delivery::native`](mail-delivery/native.md) · Native transport (feature `native`): one bounded POST to the configured endpoint over rustls, with no proxy, redirect or retry. · uses 0, used by 0
- [module `mail-delivery::transport`](mail-delivery/transport.md) · The selection rule: which provider an application uses, from its settings. · uses 0, used by 0
- [module `mail-delivery::zeptomail`](mail-delivery/zeptomail.md) · ZeptoMail configuration and request body. · uses 1, used by 0

### Row 2

- [module `mail-delivery::display`](mail-delivery/display.md) · The one rule for host display text: the sender name and the subject. · uses 0, used by 2
- [module `mail-delivery::endpoint`](mail-delivery/endpoint.md) · Strict endpoint parsing. · uses 0, used by 1
- [module `mail-delivery::mailbox`](mail-delivery/mailbox.md) · Mailbox and opaque identifier checks. · uses 0, used by 2
- [module `mail-delivery::request`](mail-delivery/request.md) · The prepared HTTP request that a host sends with its own client, and the checks that every provider shares. · uses 3, used by 2
- [module `mail-delivery::response`](mail-delivery/response.md) · Classification of one provider response into a delivery outcome. · uses 0, used by 1
