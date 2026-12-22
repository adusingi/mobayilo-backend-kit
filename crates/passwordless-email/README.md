---
type: Guide
title: passwordless-email
description: The text and HTML of the passwordless sign-in email, with the link and a six-digit code or with the link only; bounded input checks and HTML escaping, no I/O.
tags: [rust, auth, email, passwordless, cloudflare-workers]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T18:07:49+09:00" }
---

# passwordless-email

`passwordless-email` writes the sign-in email: a subject, a plain-text body and an
HTML body with the same content. It does no I/O. It neither creates nor checks a
credential: `passwordless-auth` does that, and `mail-delivery` sends the email.

- `render(SignIn { .. })`: the email with the link and the six-digit code.
- `render_link_only(LinkOnly { .. })`: the email with only the link. Its text says
  "This email has only a sign-in link.", and no part of it speaks of a code.

Both renderers have the same checks, the same look and the same escaping:

- The origin is `https`, with no path or query. The link is `https` on that origin,
  with no user info and no fragment. Both are at most 2 048 bytes
  (`MAX_URL_BYTES`), with no space, control character or backslash.
- The brand name is not blank, at most 80 bytes (`MAX_BRAND_BYTES`), and it follows the
  one rule for display text: no control character, no line or paragraph separator (U+2028, U+2029), no invisible character (the soft hyphen U+00AD, U+180E, the zero-width space U+200B, the word joiner and invisible operators U+2060 to U+2064, the byte order mark U+FEFF), no Arabic letter mark (U+061C), and no bidi embedding, override or isolate (U+202A to U+202E, U+2066 to U+2069), no a blank-looking character (U+115F, U+1160, U+3164, U+FFA0, U+206A to U+206F, U+FFF9 to U+FFFB, U+2800) or a tag character (U+E0000 to U+E007F). The joiners U+200C and U+200D and the marks
  U+200E and U+200F stay, because real languages and emoji sequences need them. The
  rule is a list, not a look-alike check: it does not catch every character that looks
  like another one (a Cyrillic letter for a Latin one, another space). The accent
  colour is six hexadecimal digits.
- The lifetime is 1 to 3 600 seconds (`MAX_EXPIRES_SECONDS`). The code is six ASCII
  digits; leading zeros count.
- Every caller value in the HTML is escaped (`& < > " '`). The HTML has no script,
  image, remote resource or tracking.
- Any bad input gives the one error `InvalidInput`. It never holds the input.
- `Email`, `SignIn` and `LinkOnly` have no `Debug`: they hold bearer credentials.

The crate builds for `wasm32-unknown-unknown`. Its only dependency is `url`.

## Use it in a Worker with D1

`examples/worker-starter/src/mail.rs` is the full adapter.

1. **Dependency.**
   `passwordless-email = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<tag>" }`
2. **Settings.** Read the site origin (for example `APP_ORIGIN`, `https://example.com`)
   and the brand name (`APP_NAME`) from Worker variables. Never take the origin from the
   `Host` header of a request.
3. **Challenge.** Issue the challenge and run its batch on D1 as the
   [passwordless-auth README](../passwordless-auth/README.md) says (steps 4 and 5). Only
   `SendDecision::Send(delivery)` gives the secrets.
4. **Link.** Build `<origin>/sign-in/link?id=<identifier>&token=<link token>` from
   `delivery.record().identifier()` and `delivery.secrets().link_token()`.
5. **Render.** The lifetime is `expires_at - issued_at` of the record. When
   `delivery.secrets().code()` is `Some(code)`, call `render`; when it is `None`, call
   `render_link_only`:

   ```rust
   use passwordless_email::{Branding, LinkOnly, SignIn, render, render_link_only};

   let brand = Branding { name: brand_name, accent: "1f5fbf" };
   let email = match code {
       Some(code) => render(SignIn { brand, origin, url: &link, code, expires_seconds }),
       None => render_link_only(LinkOnly { brand, origin, url: &link, expires_seconds }),
   }?;
   ```

6. **Send.** Pass `email.subject`, `email.text` and `Some(email.html)` to
   `mail_delivery::Message::new` and send it as the
   [mail-delivery README](../mail-delivery/README.md) says.
7. **Errors.** On `InvalidInput` send nothing and show the same neutral error page.
   Never log the input or the email.

## What the host must do itself

- Give a trusted origin from its configuration, and a brand that it trusts.
- Issue, store and consume the challenge (`passwordless-auth`), and choose
  `render_link_only` exactly when the challenge has no code.
- Pass the lifetime from the issue of the challenge, not from the time of sending.
- Send the email (`mail-delivery`), and never log the `Email` or the link.
- Translate the text, if it needs another language: the crate writes English only.

## Risks you accept

1. **The email is a bearer credential.** Anyone who can read the mailbox (forwarding,
   a shared inbox, a mail scanner) can use the link and the code until they expire.
2. **The brand name is shown as it is given.** The characters of the display-text rule
   are refused, but look-alike characters are not, and `<`, `@` and quotes are not
   either: the brand is escaped in the HTML, and the subject goes in a JSON field of
   the mail API. Do not take the brand from user input.
3. **Mail clients differ.** The HTML uses inline styles only. It was not checked in
   every mail client; the plain-text body has the same content.
4. **English only**, one look. A different text or look needs a change of the crate.
5. **Size.** The `url` dependency (IDNA and Unicode tables) adds most of the Wasm size
   (see below).

## Measurements

Measured in `examples/worker-starter` (2026-12-22, local; a measurement on a deployed
Worker is still open): the crate adds 220 KB raw, 85 KB gzip to a Worker's Wasm. The
render of the email with a code is part of the 12.5 µs of `POST /sign-in` as Wasm on
V8 (`examples/sign-in-bench`). `render_link_only` runs the same code without the
code part; it was not measured on its own.

## Build and test

- `cargo test -p passwordless-email`
- `cargo clippy -p passwordless-email --lib --target wasm32-unknown-unknown -- -D warnings`
- The exact text and HTML of both emails are golden files in `tests/fixtures/`.
