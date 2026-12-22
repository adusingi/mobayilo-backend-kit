---
type: Review
title: "Security review 19a: api-tokens, rate-limit and the mail gaps (tickets 16, 17, 18)"
description: Independent attack on the changes since v0.1.0 in api-tokens and its SQLite example, rate-limit and the starter's use of it, passwordless-email link-only and mail-delivery reply-to and sender name, with probes, 29 guard mutations and a verdict per crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:24:37+09:00" }
---

# Security review 19a: api-tokens, rate-limit and the mail gaps

Branch `docs/review-19a` at `6dafede`. Scope: `git diff v0.1.0 -- crates examples` for
tickets 16 (`crates/api-tokens`, `examples/api-tokens-sqlite`), 17 (`crates/rate-limit`,
the starter's `ClientKey`) and 18 (`crates/passwordless-email`, `crates/mail-delivery`,
the starter's `mail.rs`). Ticket 15 (agent surface) is not in scope. The reviewer wrote
none of this code.

Method: I read every changed source file, README and CHANGELOG, and tickets 16–18. I
added throwaway probe tests (one file per crate, plus one in the SQLite example with two
connections to one file), ran them with `--nocapture`, and removed them. A script applied
29 mutations one at a time, ran `cargo test` of the crate (and of the example where it
applies), and restored each file. "Run" means a probe or a mutation produced the output
quoted. "Reasoning" means I did not run it. Toolchain: rustc 1.99.1.

## Gates

| Command | Result |
| --- | --- |
| `cargo test -p api-tokens -p api-tokens-sqlite -p rate-limit -p passwordless-email -p mail-delivery` | Pass, 0 failed |
| `cargo clippy` (same packages) `--all-targets --all-features -- -D warnings` | Pass |

I did not run `cargo audit`, `cargo deny`, the wasm32 clippy, `wrangler dev` or the
starter `scripts/e2e.sh`.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `api-tokens` | **Accept after fixes** | The code holds every attack I ran (see "Attacks that did not work"). Fix the README import promise (L3). Document principal normalisation (L1) and a retried create (L2). |
| `api-tokens-sqlite` (example) | **Accept** | Each statement and batch is one unit; the races are real (two connections, one file). Its tests kill every SQL-guard mutation that I made except one defence-in-depth `CHECK` (N1). |
| `rate-limit` | **Accept after fixes** | The order in `admit` is right and well tested. The README step 4, which a host copies, leads to a hole: revoked and cross-app tokens are accepted (H1), and a token caller can choose the anonymous level (M1). |
| `passwordless-email` | **Accept** | `render` is byte-equal to the golden files; the link-only email has the same checks and escaping. Only L4 (brand accepts U+2028 and bidi characters) is open, shared with mail-delivery. |
| `mail-delivery` | **Accept after fixes** | Reply-to and sender name are correct in both JSON bodies. Fix or document the upgrade break of an existing `EMAIL_FROM_NAME` (L5). L4 is a note for the host. |

## Findings

### H1 — High — the rate-limit README lookup accepts revoked tokens and tokens of another app

Place: `crates/rate-limit/README.md:110-121` (step 4).

The step-4 sample, which the README presents as the code of each request, looks the
token up with `SELECT id, principal FROM api_tokens WHERE digest = ?1`. That table name
and the columns are the ones of `api_tokens::sql::SCHEMA`, so a host that uses both
crates copies it. It has no `revoked_at IS NULL`, no `app = ?`, no shape check before the
hash and no `subtle` compare. Step 5 then says `Ok(Admitted::Token(principal))`:
"Continue as `principal`".

Proof (run): in the SQLite example, with two connections to one file, I created a token
for `user-1` in `app-b`, revoked it with `sql::revoke` (1 changed row), and ran the README
statement with the SHA-256 of the token text:
`PROBE readme-sql rows=1 principal=user-1 (revoked, app-b, asked from any app)`.

Effect: a revoked (or leaked, then revoked) API key keeps working for its principal, in
every app that shares the table, on every route that follows the README.

Fix: in step 4, read the headers with `TokenFormat::from_headers` before `admit` (pure, no
database), and in the closure run `api_tokens::sql::find_active(app, &presented)` and
`FindActive::accepted`. Use `TokenKey::new(&active.id().to_string())`. Add a doc test or
a compile check of the step-4 code against `api-tokens`.

### M1 — Medium — the README header read lets a token caller choose the anonymous level

Place: `crates/rate-limit/README.md:109-110`; the cause is the API shape
`crates/rate-limit/src/admit.rs:98` (`token: Option<&str>`).

Step 4 takes the token with `strip_prefix("Bearer ")`: exact case, one space, and no
`X-API-Key`. `api-tokens` accepts `bearer` in any case and `X-API-Key`
(`crates/api-tokens/src/header.rs`).

Proof (run): `strip_prefix("Bearer ")` on `"bearer tok"` and `"BEARER tok"` gives `None`;
on `"Bearer  tok"` it gives `" tok"`. `TokenFormat::from_headers(Some("bearer app_…"),
None)` gives `Ok(Some(_))`, and `from_headers(None, Some("app_…"))` gives `Ok(Some(_))`.

Effect (reasoning): with the README glue, a caller with a valid token who sends
`bearer …` or `X-API-Key` gets `Admitted::Anonymous`; it is counted at the anonymous
level and never at the token level. A host that then authenticates the request with
`api-tokens` does the token lookup outside `admit`, which is the order that the crate
says it prevents. The caller picks the level that suits it.

Fix: make `admit` take what the host parsed (for example a generic `Option<T>` passed to
the closure), and show the glue with `from_headers` first: `Err` is 401 before any
count of the token, `Ok(None)` is anonymous, `Ok(Some(presented))` goes to the closure.
Say in "What the host must do itself" that the same parser decides "token or not" for
`admit` and for authentication.

### L1 — Low — a principal is byte-exact, and nothing says that the host must normalise it

Place: `crates/api-tokens/src/check.rs:13-19`; README step 4 and step 9.

Proof (run): a token created for `Person@Example.com`, then
`revoke_all(app, "person@example.com")` gives 0 changed rows; the token stays active, and
`list(app, "person@example.com")` is empty. A trailing space is refused
(`Err(Refused(InvalidInput))`), so only case and other spellings split a person.

Effect: an import with another spelling than the session (for example a mixed-case email
of the old system) gives tokens that the owner cannot see, revoke, or end with
"sign out everywhere".

Fix: README: the principal must be the same canonical value as the session (an opaque
user id is best; else the lower-case email); the import job must map old principals to
that value.

### L2 — Low — a retried create after an unknown outcome stores a token that is never shown

Place: `crates/api-tokens/src/sql/create.rs:43-50`; README step 4.

Proof (run): the same `sql::create` batch run twice (a retry after a lost reply):
`AtMost(5)`: `first=Ok(Some(1)) retry=Err(Unavailable) active_after=true count=1`;
`Replace`: the same. The unique digest makes the retry fail and roll back.

Effect: the host sees an error, does not show the token, but the token is active and
holds a slot of the limit. A host that retries with a new token (as `create_token` of the
example does on each call) fills the limit with tokens that nobody holds. No secret leaks.

Fix: README: after an unknown outcome, do not retry; list the tokens and let the owner
revoke the unnamed one, or retry the same batch and treat a unique-constraint error as
"maybe stored, not shown".

### L3 — Low — the import promise is wider than the parser

Place: `crates/api-tokens/README.md:46-49`.

The README says "The old tokens keep working when their prefix is the prefix of the
`TokenFormat`." `parse` also needs exactly 32 base64url characters after the prefix.

Proof (run): `TokenFormat::new("app_")`, `parse("app_0123456789abcdef0123456789abcdef0123")`
(36 characters after the prefix) gives `Err(MalformedToken)`; its digest can be imported,
but the token never signs in. The import also has no revoked state: a row of the old
system that was revoked becomes active (reasoning: `IMPORT_TOKEN` has no `revoked_at`).

Effect: an operator imports, deletes the old system, and every old key stops working; or
re-activates keys that the old system had revoked.

Fix: "…when they have the prefix and exactly 32 base64url characters"; and "import only
active rows; revoke after the import what the old system had revoked".

### L4 — Low (effect unproven) — display text accepts bidi, zero-width and U+2028 characters

Place: `crates/mail-delivery/src/mailbox.rs:17-23`, `crates/passwordless-email/src/check.rs:26-32`,
`crates/mail-delivery/src/message.rs` (subject check).

Proof (run): `with_sender_name` accepts `Acme <admin@bank.example>`, `"Acme", x`,
`Ac\u{202e}me` and `Ac\u{200b}me`. `Message::new` accepts the subject
`Sign in to A\u{2028}B`, and `render_link_only` accepts the brand `A\u{2028}B\u{202e}`,
while the sender name refuses U+2028. Both values are host settings, not request input.

Effect: unproven. I sent nothing to ZeptoMail, so I do not know how it quotes `<`, `@`,
`"` or `,` in `from.name`; a name that looks like an address can mislead a reader.

Fix: refuse Unicode format characters (`Cf`: U+200B–U+200F, U+202A–U+202E, U+2066–U+2069)
in names, brand and subject, and U+2028/U+2029 in subject and brand as in the sender name;
optionally refuse `<`, `>`, `@` and `"` in the sender name.

### L5 — Low — an existing `EMAIL_FROM_NAME` setting can stop all mail after the upgrade

Place: `crates/mail-delivery/src/transport.rs:81-93`; CHANGELOG `:31`, README `:77`.

Before this change `from_vars` ignored `EMAIL_FROM_NAME`. Now it reads it and refuses a
bad value.

Proof (run): `from_vars` (production, token and sender set) with `EMAIL_FROM_NAME` `""`,
`"  "`, or an 83-byte legal name gives `Err(SenderName)`.

Effect: a Dokploy app that already had the variable (for example from a TypeScript
sender, or an empty line) fails to configure mail after it updates the crate. The
CHANGELOG says "A caller that uses neither sends the same JSON as before", which is not
true for such a deployment.

Fix: a CHANGELOG "Changed" entry that names the new failure; optionally treat an empty
value as absent.

## Notes (no finding)

- **N1 — mutations that survive (all defence in depth, run).** `SCHEMA` without
  `CHECK(typeof(digest) = 'blob' AND length(digest) = 32)`; `ClientKey` without the
  45-byte cap (the parse refuses long text anyway); `Message::validate` without the
  reply-to check (the field is set only through `with_reply_to`, which checks).
- **N2 — rare IPv6 forms share one key (run).** `::1.2.3.4` and `::5.6.7.8`
  (IPv4-compatible, deprecated) both give `client:::/64`; two Teredo addresses of one
  server give `client:2001:0:4136:e378::/64`. That is stricter, not a bypass.
- **N3 — send-limit client ids changed.** The starter's send limits now use
  `client:<address>`; existing rows count as another client (ticket 17 says it).
- **N4 — revoke against use.** A request that found its token before a revoke finishes
  (README risk 1). The example test shows that a touch after the revoke changes nothing.

## Attacks that did not work

All run unless marked reasoning.

- **Header combinations.** `Basic abc` with a valid `X-API-Key`: one token. `Bearer` alone,
  `Bearer` with an empty `X-API-Key`, two different tokens, a joined `a, b` value, a tab
  after the scheme: refused. A leading space (` Bearer …`) gives `Ok(None)`; the Fetch
  standard strips leading white space from header values, so a Worker never sees it
  (reasoning).
- **Shape.** Length is checked first; prefix, alphabet and length mutations are killed.
- **Other principal or app.** Revoke by id with another principal or app: 0 rows; find in
  another app: none; import of a stored digest for another principal: nothing moves.
- **Limit and `Replace`.** The example's 25 rounds of two parallel `Replace` and 4 parallel
  `AtMost(2)` creates hold; counting revoked rows in the limit, list without principal,
  `revoke_all` without principal and touch without app are killed.
- **Touch.** A crate-side skip removed, `revoked_at` guard removed: killed. The guard
  `last_used_at <= now - interval` never moves the time back.
- **Integers and times.** Ids at 2^53, milliseconds, negative times and a bad stored
  `last_used_at` are refused (`check::id` and `check::time` mutations killed).
- **Secrets in output.** `NewToken`, `PresentedToken`, `TokenDigest`, `Value`,
  `ActiveToken`, `FoundRow`, `Hint`, `TokenKey`, `Message` have no `Debug`; errors carry no
  data; `MailConfig` and `MailpitConfig` `Debug` omit the sender and its name.
- **Rate-limit order.** Removing the anonymous count, counting an unknown token as
  anonymous, a shared key with the token prefix, IPv4-mapped kept as IPv6: killed.
  `::ffff:0102:0304` gives `client:1.2.3.4`; upper-case IPv6 gives one canonical key;
  `01.2.3.4`, a space, brackets and a list give `client:unknown`. A client key and a token
  key cannot be equal (different prefixes). A cancelled `admit` future returns no
  `Admitted` (reasoning). `Retry-After` equal to the period matches the binding as
  documented by Cloudflare (period 10 or 60 s, approximate, per location); I could not
  prove that it is wrong.
- **Mail.** Reply-to with the recipient check (removal killed), sender name control
  characters, line breaks, U+2028, end spaces and length (mutations killed), both in the
  message bound (killed). Brand, link and code are escaped in HTML; the link must be
  HTTPS on the origin. The link-only text and HTML have the same content as fixtures
  (mutations of either killed), and `render` is byte-equal to its v0.1.0 golden files.
  A link-only email offers nothing to guess: it has no code, and its text says so.

## Not checked

D1 itself, `wrangler dev`, the starter e2e script, ZeptoMail (no real email), wasm32
builds, `cargo audit` and `cargo deny`.
