---
type: Reference
title: mail-delivery
description: Prepares one transactional email request for the ZeptoMail HTTP API or a loopback Mailpit, and classifies the answer; the host sends it with its own HTTP client.
---

# mail-delivery

Maintained by adusingi. AI tools wrote much of the code.

`mail-delivery` sends one transactional email over HTTP. It never uses SMTP.

- **Production:** the ZeptoMail HTTP API, default endpoint
  `https://api.zeptomail.com/v1.1/email`, header `Authorization: Zoho-enczapikey <token>`.
- **Development:** a local Mailpit, `POST <base>/api/v1/send`. Loopback hosts only.

The crate does no I/O by default. The transport port has three steps:

1. `MailTransport::prepare(&message)` validates the message and returns a
   `PreparedRequest`: URL, headers and a bounded JSON body.
2. Your host sends that `POST` with its own client: a Worker `fetch`, the
   `native` feature, or a test fake.
3. `PreparedRequest::classify(status, content_length, body)` returns a
   `DeliveryOutcome`: `Accepted` (with the provider id), `Rejected` (HTTP
   status only) or `Unknown` (with a reason). `Unknown` is not safe to resend.

Default features build for `wasm32-unknown-unknown` and have no Workers
dependency. The `native` feature adds `NativeTransport` (reqwest with rustls).

## Selection rule

`MailTransport::from_vars(var, namespace, deployment)` reads your settings.
`deployment` is `Deployment::Production` or `Deployment::Development`. Your
code declares it (for example per build or per Worker), not a variable, so a
missing variable cannot turn production into development.

Never derive it from `cfg!(debug_assertions)`: a debug build that is deployed
would become development. When you need a setting (for example for
`wrangler dev`), let only the exact value `development` select development,
and make everything else, a missing value too, production:

```rust
fn deployment(setting: Option<&str>) -> Deployment {
    match setting {
        Some("development") => Deployment::Development,
        _ => Deployment::Production, // unknown or missing: fail closed
    }
}
```

1. In production, `MAILPIT_ENABLED=true` is an error
   (`InvalidInput::MailpitInProduction`), whatever else is set.
2. ZeptoMail when `ZEPTOMAIL_SEND_MAIL_TOKEN` is set. It wins over Mailpit.
   A token that is present but empty or blank is an error
   (`InvalidInput::Credential`), not "unset".
3. Else Mailpit, only when `MAILPIT_ENABLED` is exactly `true` and
   `MAILPIT_URL` is set. `MAILPIT_URL` without the switch is an error
   (`InvalidInput::MailpitDisabled`): a deployment that lost its token but
   kept a development URL fails loudly and sends nothing to a sink.
4. Else `MailTransport::NotConfigured`. Every `prepare` on it fails with
   `InvalidInput::NotConfigured`, so mail is never dropped in silence.

A setting that is present but invalid is an error. It never falls through to
the next provider.

## Configuration

| Variable | Required | Meaning |
| --- | --- | --- |
| `ZEPTOMAIL_SEND_MAIL_TOKEN` | for ZeptoMail | The "Send Mail" token. A leading `Zoho-enczapikey ` is removed. Format: see "The token" below. Keep it in a secret store. |
| `EMAIL_FROM` | yes, for both | Sender mailbox, verified in the ZeptoMail account. Canonical lowercase. |
| `EMAIL_FROM_NAME` | no | Sender display name, for example the product name. 1 to 80 bytes, no space at either end, and the rule for display text (see "Security notes"). Empty or only white space counts as absent (Compose files pass empty values); any other invalid value is an error (`InvalidInput::SenderName`). |
| `MAILPIT_URL` | for Mailpit | Mailpit base URL, for example `http://127.0.0.1:8025`. Host must be `127.0.0.1`, `[::1]` or `localhost`. |
| `MAILPIT_ENABLED` | for Mailpit | Exactly `true` enables Mailpit (development only); `false` or unset disables it. Any other value is an error. |

### The token

Paste the "Send Mail" token as ZeptoMail shows it, with or without the
leading `Zoho-enczapikey `. Spaces and line breaks at either end are removed.
The token itself can have:

- 16 to 512 bytes in total;
- ASCII letters, digits and `_ - . + /`;
- at the end, one or two `=` (Base64 padding).

`InvalidInput::Credential` means that `ZEPTOMAIL_SEND_MAIL_TOKEN` is present
but does not have this format: it is empty or blank, too short or too long,
it has `=` that is not padding at the end (in the middle, or three or more),
or it has another character, for example a space or a line break inside it,
quotes around it, a control character or a non-ASCII character. The check
runs before any request, so ZeptoMail gets nothing. Copy the token again from
the ZeptoMail account, without quotes, and redeploy. The error names the
setting only; it never shows the token.

## Reply-to and sender name

Both are optional. A caller that uses neither sends the same JSON as before.

- **Sender name.** `EMAIL_FROM_NAME`, or `MailConfig::with_sender_name(name)?` and
  `MailpitConfig::with_sender_name(name)?` in code. ZeptoMail gets `from.name`, Mailpit
  `From.Name`.
- **Reply-to.** `Message::new(..)?.with_reply_to(mailbox)?` for one message, for example
  the visitor of a contact form. ZeptoMail gets `reply_to: [{ "address": .. }]`, Mailpit
  `ReplyTo: [{ "Email": .. }]`. The mailbox has the check of the recipient: canonical
  lowercase, on a real domain, without a display name. Lowercase and trim a visitor's
  address before you pass it; the error is `InvalidInput::ReplyTo`.

Both count in the message bound of 16 KiB. The field names follow the ZeptoMail
"Send email" API reference and the Mailpit send API (checked on 2026-12-22).

**The rule for display text as functions.** `is_display_text(text)` says whether a text
passes the rule of the subject and the sender name (below, "Security notes"), without
their length limits. `clean_display_text(text, max_bytes)` removes what the rule refuses
(a line break is removed, not replaced: `"A\nB"` gives `"AB"`), trims white space at
both ends and cuts to at most `max_bytes` at a character boundary. Use it for a name that
a user typed and that becomes a sender name or a subject:

```rust
let name = mail_delivery::clean_display_text(&typed, mail_delivery::MAX_SENDER_NAME_BYTES);
let config = if name.is_empty() { config } else { config.with_sender_name(&name)? };
```

The cut can split a sequence that shows as one sign (for example an emoji with a
joiner); check the result when that matters.

The ZeptoMail endpoint is code configuration, not a variable:
`MailConfig::with_endpoint(ZeptoMailEndpoint::parse(url)?)`. A variable could
send the token to another host after one wrong setting.

## Cloudflare Worker

```rust
use mail_delivery::{Deployment, DeliveryOutcome, MailTransport, Message, UnknownReason, MAX_RESPONSE_BYTES};
use worker::{AbortSignal, Env, Fetch, Headers, Method, Request, RequestInit, RequestRedirect};

async fn send(env: &Env, message: &Message) -> worker::Result<DeliveryOutcome> {
    let var = |name: &str| env.secret(name).or_else(|_| env.var(name)).ok().map(|v| v.to_string());
    let transport = MailTransport::from_vars(var, "my-app", Deployment::Production)
        .map_err(|e| e.to_string())?;
    let request = transport.prepare(message).map_err(|e| e.to_string())?;
    let headers = Headers::new();
    for (name, value) in request.headers() {
        headers.set(name, value)?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_redirect(RequestRedirect::Manual)
        .with_body(Some(js_sys::Uint8Array::from(request.body()).into()));
    // One time limit for the request and the answer body together.
    let signal = AbortSignal::from(worker::web_sys::AbortSignal::timeout_with_u32(10_000));
    let unknown = |signal: &AbortSignal| Ok(DeliveryOutcome::Unknown {
        reason: if signal.aborted() { UnknownReason::Timeout } else { UnknownReason::Network },
    });
    let outgoing = Request::new_with_init(request.endpoint(), &init)?;
    let Ok(mut response) = Fetch::Request(outgoing).send_with_signal(&signal).await
    else { return unknown(&signal) };
    let length = response.headers().get("content-length")?.and_then(|v| v.parse::<u64>().ok());
    if length.is_some_and(|n| n > MAX_RESPONSE_BYTES as u64) {
        return Ok(request.classify(response.status_code(), length, &[]));
    }
    let Ok(body) = response.bytes().await else { return unknown(&signal) };
    Ok(request.classify(response.status_code(), length, &body))
}
```

The `fetch` of a Worker has no time limit of its own. Give it one (`AbortSignal`,
here 10 seconds): a send in `ctx.wait_until` is cancelled 30 seconds after the answer
without a trace, and a send before the answer holds the visitor. A send that the limit
stops is `Unknown(Timeout)`: the provider may still have accepted the message, so log
it and do not resend it.

Set the token with `wrangler secret put ZEPTOMAIL_SEND_MAIL_TOKEN`. Use
`RequestRedirect::Manual`: a redirect must never carry the token to another host.
Without a `content-length`, `bytes()` reads the whole answer before `classify`
bounds it; read the stream in chunks if that matters to you.

## Native application

```toml
mail-delivery = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<tag>", features = ["native"] }
```

```rust
use mail_delivery::{Deployment, MailTransport, Message, NativeTransport};
use std::time::Duration;

// `deployment` as in "Selection rule": only `APP_DEPLOYMENT=development` is development.
let deployment = deployment(std::env::var("APP_DEPLOYMENT").ok().as_deref());
let transport = MailTransport::from_vars(|name| std::env::var(name).ok(), "my-app", deployment)?;
if !transport.is_configured() {
    eprintln!("mail is not configured: sign-in email cannot be sent");
}
let mailer = NativeTransport::new(transport)?;
let message = Message::new("sign-in:7f3a", "reader@example.com", "Sign in", "Code 012345", None)?;
let outcome = mailer.send(&message, Duration::from_secs(5)).await?;
```

`NativeTransport` makes one attempt: no proxy, no redirect, no retry, a 2 s
connect timeout and at most 8 s in total. It is HTTPS only, except for an
`http` endpoint on a loopback host.

## Security notes

- The token has no `Display`. `Debug` of `MailConfig`, `MailpitConfig` and
  `MailTransport` shows only the endpoint and the namespace.
  `Message` and `PreparedRequest` have no `Debug`.
- `InvalidInput` names the field that failed, never the value.
  `DeliveryOutcome` holds only a status, a reason or the provider id.
  The crate does not log.
- `PreparedRequest::authorization`, `headers` and `body` return secret and
  private data for your HTTP client only. Never log them.
- Endpoints are checked with an allowlist: `https`, a lowercase host, an
  optional port and a plain path. User info, query, fragment, percent escapes
  and dot segments are refused. `http` is allowed only on a loopback host.
- Mailpit accepts only a loopback base URL, and only with
  `MAILPIT_ENABLED=true` outside production. A deployed app with
  `MAILPIT_URL` set by mistake gets an error, and it never sends to a mail
  sink, also when the sink is on the same host (a sidecar or host network).
- Sender and recipient must be canonical lowercase mailboxes on a real domain.
  `localhost`, `.test` and `.invalid` are refused. Open and click tracking are off.
- **One rule for display text**, the sender name and the subject: no control character, no line or paragraph separator (U+2028, U+2029), no invisible character (the soft hyphen U+00AD, U+180E, the zero-width space U+200B, the word joiner and invisible operators U+2060 to U+2064, the byte order mark U+FEFF), no Arabic letter mark (U+061C), and no bidi embedding, override or isolate (U+202A to U+202E, U+2066 to U+2069), no a blank-looking character (U+115F, U+1160, U+3164, U+FFA0, U+206A to U+206F, U+FFF9 to U+FFFB, U+2800) or a tag character (U+E0000 to U+E007F). So the
  text cannot add a header line or hide what a reader sees. The joiners U+200C and
  U+200D and the marks U+200E and U+200F stay, because real languages and emoji
  sequences need them. The rule is a list, not a look-alike check: it does not catch
  every character that looks like another one (a Cyrillic letter for a Latin one,
  another space), so a name can still imitate a brand. A sender name has also at most
  80 bytes and no space at either end. The reply-to mailbox has the strict check of the recipient.
- Message (16 KiB), request and response (16 KiB) sizes are bounded.
- The token stays in memory as a plain `String`; the crate does not zero it.

## What the host must do itself

- Keep the token in a secret store, and declare the `Deployment` in code.
- Send the prepared request with its own client, with no redirect, and pass the whole
  answer to `classify`.
- Keep a durable record of each message id, and never resend after `Unknown`
  (the provider may have sent it).
- Lowercase and trim the recipient and the reply-to mailbox before it builds the
  `Message`, and never log a `PreparedRequest`, its headers or its body.
- Choose a sender name that it trusts; the crate checks only its form.

## Risks you accept

1. **`Unknown` is not safe to resend.** After a timeout or an unclear answer the email
   may be sent. A resend can deliver it twice; no resend can lose it.
2. **No idempotency key.** `client_reference` correlates; ZeptoMail does not
   deduplicate on it.
3. **A reply-to mailbox is not verified.** A contact form that sets the visitor's
   address lets anyone choose where a reply goes. Do not send a reply automatically.
4. **The sender name is shown as it is given.** Look-alike characters are not refused.
   `<`, `>`, `@`, `,` and quotes are not refused either: the name goes in a JSON field
   (`from.name`, `From.Name`), and the provider writes the `From` header. How ZeptoMail
   quotes them is not verified, so a name such as `Acme <admin@bank.example>` can look
   like an address to a reader. Choose the name in your configuration; never take it
   from user input.
5. **The token stays in memory** as a plain `String`.

## Measurements

Measured in `examples/worker-starter` (2026-12-22, local; a measurement on a
deployed Worker is still open): the crate adds 100 KB raw, 43 KB gzip to a
Worker's Wasm. Selection, `prepare` and `classify` of
one sign-in email are part of the 12.5 µs of `POST /sign-in` as Wasm on V8
(`examples/sign-in-bench`). The `fetch` part of the Worker snippet above runs
unchanged in that example (`src/mail.rs`), against a local Mailpit under
`wrangler dev`.
