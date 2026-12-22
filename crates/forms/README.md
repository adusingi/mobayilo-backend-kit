---
type: Guide
title: forms
description: Public forms for Rust and Cloudflare Workers — contact and feedback forms whose fields are checked by one const definition, written as accessible HTML without JavaScript, and guarded by layers that need no account at another service (same origin, a trap field, a signed stamp, a link limit, one send per stamp and daily limits in one SQL statement), with an optional Turnstile check.
tags: [rust, forms, spam, cloudflare-workers, d1, sqlite, accessibility]
---

# forms

Maintained by adusingi. AI tools wrote much of the code.

Contact and feedback forms with spam protection. One `const` definition of the fields
checks a `POST` and writes the HTML, so the two cannot disagree. The protection is in
layers, and none of them needs an account at another service. Cloudflare Turnstile is
an optional extra layer.

The crate is pure: no I/O, no database and no clock. The app passes the time, runs the
SQL of `forms::sql` with its own driver, sends the email with `mail-delivery`, and
counts the minute limits with `rate-limit`. It builds for `wasm32-unknown-unknown`
(Cloudflare Workers) with no feature flag and no C compiler.

## What it guarantees

- **One definition.** A form is a `const`: `Form::new(name, &[Field::line(..), ..])`.
  A wrong definition (a name twice, the shortest length above the longest, a name that
  the crate uses itself, an empty choice) **does not compile** when the form is a
  `const`; `Form::try_new` gives the `DefinitionError` in one test call.
- **Reading a `POST`.** The body is read only up to `Form::max_body_bytes` (every field
  at its longest, in the longest encoding). A field that comes twice refuses the form.
  Unknown fields are ignored. The answer is `Accepted` with the checked values, or a
  `Refusal` that keeps the typed values and gives one `Problem` for each field.
- **Checked values.** Lengths are in characters (Unicode scalar values), after the white
  space at both ends is removed. A text of many lines has its line breaks as `\n`; the
  other kinds lose their line breaks (as the browser does). An email address is accepted
  only when `mail-delivery` accepts it as a reply-to address, and the checked value is
  in lowercase.
- **Accessible HTML without JavaScript.** `Form::html` gives a label for each field, the
  hint and the problem tied with `aria-describedby`, `aria-invalid`, `autofocus` on the
  first field with a problem (the focus moves without a script), the right `type`,
  `autocomplete`, `minlength` and `maxlength`, "(optional)" on optional fields, and every
  value escaped. It has no CSS, no inline style and no script, so a strict content
  security policy works. The class names have one prefix that the app chooses. An app
  that writes its own HTML takes only `Form::hidden_fields` (the stamp and the trap).
- **Same origin.** `check_request` refuses a `POST` from another site with the rule of
  `passwordless_auth::request_is_same_origin` (a test keeps the two equal for every
  combination of the headers), and a body that is too large or has no `Content-Length`,
  before the body is read.
- **Trap field.** `extra_details`, inside an element with the `hidden` attribute: not
  shown, not reached with Tab, not in the accessibility tree. It has `tabindex="-1"`,
  `autocomplete="off"`, and the ignore attributes of 1Password (`data-1p-ignore`),
  LastPass (`data-lpignore`), Bitwarden (`data-bwignore`) and Dashlane
  (`data-form-type="other"`). Its name has no autofill meaning. A value in it refuses
  the form.
- **Signed stamp.** A hidden value `1.<time>.<nonce>.<mac>`: the time when the page was
  made, 16 random bytes, and an HMAC-SHA256 over the form name, the time and the nonce,
  with a key that HKDF-SHA256 derives for this purpose from the app's 32-byte master
  key. A changed stamp, a stamp of another form or another key, and a missing stamp are
  refused. A send less than 3 seconds or more than 24 hours after the page is refused
  too, but it is not proof of a bot: the refusal keeps the values, and the page shows
  them again with a new stamp. `StampPolicy::new(min, max)` sets both times (at most 7
  days).
- **One send for each stamp, and daily limits, in one statement.** `sql::record` runs
  after every other check and before the send. One guarded `INSERT` stores the send
  only while the stamp is new and the last 24 hours have fewer than 10 sends of the
  client, 30 of its network and 200 of the form (`DailyLimits::new` changes them). The
  three counts and the insert are one atomic unit, so parallel requests cannot pass a
  limit, and two sends of one stamp send once. A second send of a stamp (a double click,
  the back button, a replay) is `SendDecision::AlreadySent`, also when a limit is
  reached; a reached limit is `LimitReached`; a storage failure is `Unavailable`, and
  nothing is sent. The table holds only keyed digests (of the stamp nonce, the client
  key and the network key, bound to the form), the form name, the time, and a count of
  replays. Each count uses its own index, also without statistics.
- **Links.** At most 2 links (`http://`, `https://` or `www.`, in any case) in a field
  of one line or of many lines. `Field::links(Some(n))` changes it, `links(None)` turns
  it off. The problem says how many links are allowed, so a person can correct the text.
- **Turnstile, optional and off by default.** `turnstile::siteverify` makes the
  Siteverify request; `turnstile::read_siteverify` reads the answer: `Passed` only with
  `success`, the expected host name and the expected action (the form name).
  `Refused(reason)` for a token that is missing, malformed, invalid or spent.
  `Unclear` for anything else (a network error, a status other than 200, an answer that
  cannot be read, an error of Cloudflare or of the secret): the app chooses.
- **No secret in a log.** Keys, stamps and SQL parameters have no `Debug`. The `Debug`
  of an `Entry`, `Checked` or `Accepted` shows only field names, lengths and problems.
  No error carries a value.

## Use it in a Worker with D1

The `worker-starter` example has a working contact page with every layer except
Turnstile (`examples/worker-starter/src/routes/contact.rs`), and its end-to-end and
browser tests.

1. **Schema.** Put `forms::sql::SCHEMA` in a D1 migration.
2. **Keys.** `let keys = FormKeys::new(&master)?;` with the app's 32-byte master key
   (for example the one of `passwordless-auth`: the salt and the labels differ).
3. **Definition.**

   ```rust
   use forms::{Field, Form};

   const CONTACT: Form = Form::new("contact", &[
       Field::line("name", "Your name").required().chars(2, 80).autocomplete("name"),
       Field::email("email", "Your email address").required(),
       Field::text("message", "Message").required().chars(10, 3_000),
   ]);
   ```

4. **Time.** Every `now` is Unix **seconds**: on a Worker
   `let now = (js_sys::Date::now() / 1000.0).floor() as i64;`.
5. **The page** (`GET`): a new stamp for each page,
   `let stamp = keys.stamp(&CONTACT, now)?;` then
   `CONTACT.html(&Page { action: "/contact", class_prefix: "contact-", submit: "Send",
   stamp: &stamp, turnstile_site_key: None }, &Entry::new(&CONTACT))`.
   Send `Cache-Control: no-store`, so that a page from a cache does not repeat a stamp.
6. **The `POST`**, in this order:
   1. `forms::check_request(&CONTACT, &RequestHeaders { sec_fetch_site, origin,
      content_length }, own_origin)`. Pass the headers as the browser sent them, and the
      origin from the configuration, never from `Host`. Set
      `Referrer-Policy: strict-origin` (not `no-referrer`: Chromium then sends
      `Origin: null`, and the check refuses the form).
   2. Read the body, then `CONTACT.receive(&keys, &body, now, StampPolicy::DEFAULT)?`.
      A `Refusal`: show the page that "What to show" names.
   3. Optional: Turnstile (below).
   4. Build the message. Put visitor text in the subject only through
      `mail_delivery::clean_display_text(text, 80)`; the address of the email field is
      ready for `Message::with_reply_to`. Check that `MailTransport::prepare` accepts
      it, so that nothing is counted for a message that cannot go out.
   5. `let record = sql::record(&keys, &accepted, client.as_str(), network.as_str(),
      DailyLimits::DEFAULT, now)?;` with `ClientKey::from_address` and
      `NetworkKey::from_address` of `rate-limit` (from `CF-Connecting-IP`). Run
      `record.statement()` as **one** statement and give the `replays` column of its
      rows to `sql::decide`; give `Err(())` when the statement failed.
   6. `SendDecision::Send`: send the message now, once. Do not retry a send whose
      outcome is unknown: the stamp is used.
7. **Prune** from a cron trigger: `sql::prune(now, StampPolicy::DEFAULT)?` as one
   statement. It keeps every row whose stamp can still come back.

The D1 adapter binds `Value::Integer` as a JavaScript number (all integers are below
2^53), `Value::Text` as a string and `Value::Blob` as a `Uint8Array`.

## What to show

Never "sent" when nothing was sent: a person who reads "sent" loses the message. Each
answer is a type, so the page can say what happened.

| Answer | Status | The page says |
| --- | --- | --- |
| `Refusal::CrossSite`, `TooLarge`, `Malformed`, `Trap`, `BadStamp` | 403, 413, 400 | Not sent. The form again, so the person can write the message there. |
| `Refusal::TooFast(entry)`, `TooOld(entry)` | 422 | Not sent **yet**: the values again with a new stamp, "send it again". |
| `Refusal::Invalid(entry)` | 422 | Not sent: the values, each problem at its field, a new stamp. |
| `Turnstile::Refused` | 422 | Not sent: try the check again. |
| `SendDecision::AlreadySent` | 409 | This form was already sent, so it was not sent again; the values with a new stamp, in case the first answer was an error. |
| `SendDecision::LimitReached` | 429 | Not sent: too many messages today; try tomorrow, or another way to reach you. |
| `SendDecision::Unavailable`, a rejected send | 503 | Not sent: try again in a few minutes. |
| An unknown outcome of the send | 503 | We could not confirm the send; a second send can arrive twice. |
| The provider accepted the message | 200 | Sent. |

## Turnstile (optional)

Turnstile needs a widget in the Cloudflare dashboard (a site key and a secret), the
script of Cloudflare on the page, and two entries in the content security policy:
`script-src https://challenges.cloudflare.com` and `frame-src
https://challenges.cloudflare.com` (or a nonce on the script). The page then needs
JavaScript, and a visitor without it cannot pass the check.

1. Set `Page::turnstile_site_key`: `Form::html` adds the widget with
   `data-action` = the form name (a form name has at most 32 characters, the limit of an
   action).
2. After `receive`: `turnstile::siteverify(secret, accepted.turnstile_token(),
   Some(ip))`. `Err(answer)` needs no request. `Ok(request)`: `POST` its `body()` to its
   `url()` with its `content_type()`, with a time limit and no redirect.
3. `turnstile::read_siteverify(status, &body, &Expected { hostname, action:
   CONTACT.name() })`. `Unclear` is your choice: refuse (and say that nothing was
   sent), or let the other layers decide.

Tests use only the test keys of Cloudflare's documentation as constants; they send
nothing to Cloudflare.

## What the host must do itself

- Send `Cache-Control: no-store` on the form page, and a new stamp on each page.
- Keep the trap hidden: do not give the trap a CSS rule that shows it. A rule
  `[hidden]{display:none!important}` protects it from a `display` rule of the page.
- Count the minute limits with `rate-limit` (for example 5 a minute for one client):
  the daily limits do not stop a burst.
- Send the email with `mail-delivery`, only after `SendDecision::Send`.
- Run the prune from a cron trigger, and the migration before the Worker.
- Choose what happens with `Turnstile::Unclear`.

## Risks you accept

1. **A person can be refused.** A send within 3 seconds (a fast paste, an assistant), a
   password manager that fills the trap in spite of the attributes, or a third link in
   a message is refused. The values stay on the page, and the text says what to do.
2. **A bot that runs a browser passes** the trap, the stamp and the same-origin check:
   they stop simple bots and replays, not a person who is paid to send spam. The daily
   limits bound the volume; Turnstile adds a check of the browser.
3. **One network shares a limit.** All clients behind one IPv4 address (an office, a
   mobile provider) share the 10 and the 30 a day; an IPv6 /48 shares the 30. A missing
   address shares one key with all other missing addresses.
4. **A stamp can be used once, from anywhere, for 24 hours.** It is not bound to a
   browser or a client. A bot can take many stamps from the page; the daily limits
   count the sends, not the stamps.
5. **A used stamp is known only until the prune.** The prune keeps the rows of the
   longest stamp age, so a stamp cannot come back after its row is gone.
6. **An unknown outcome of the send uses the stamp.** The record is before the send; a
   lost answer of the provider counts the send, and a retry of the same stamp is
   "already sent".
7. **Lengths in characters differ from the browser** for characters outside the Basic
   Multilingual Plane (for example emoji): the browser counts two, the crate one. The
   browser is then the stricter one for `maxlength`, and the crate for `minlength`.
8. **The link count is a rule of text**, not a parser: `example.com` without `www.` or a
   scheme is not counted.

## Sizes

Measured on 2026-12-23, locally (Rust 1.99, release with LTO and `opt-level = 3`):

- A `cdylib` for `wasm32-unknown-unknown` that makes a stamp, writes the HTML, receives
  a body, builds the record and reads a Siteverify answer: 187 491 B raw, 72 101 B gzip
  -9, with `mail-delivery`, `serde_json` and the RustCrypto crates, which a Worker often
  has already.
- The `worker-starter` Worker (`worker-build --release`, with its `wasm-opt`), before and
  after its contact page: 687 170 B → 743 814 B raw (+56.6 KB), 247 763 B → 265 814 B
  gzip -9 (+18.1 KB).
- The CPU time on a deployed Worker is not measured yet.

## Build and test

- `cargo test -p forms -p forms-sqlite`
- `cargo clippy -p forms --lib --target wasm32-unknown-unknown -- -D warnings`
- `bash scripts/e2e.sh` and `bash scripts/browser.sh` in `examples/worker-starter`.
