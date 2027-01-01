---
type: Guide
title: api-tokens
description: API keys for Rust and Cloudflare Workers — a readable prefix and 192 random bits, stored only as a SHA-256 digest, read from Authorization Bearer or X-API-Key, with permissions that the product names, and the D1 and SQLite storage contract for create, find, touch, list, change permissions, revoke and import.
tags: [rust, auth, api-keys, cloudflare-workers, d1, sqlite]
---

# api-tokens

Maintained by adusingi. AI tools wrote much of the code.

API keys for scripts, agents and other programs that call an API for a user. A token
looks like `app_live_` and 32 base64url characters. The crate is pure (no I/O, no
database dependency). It makes and checks tokens, reads them from the request headers,
and gives the exact SQL; the host runs the SQL with its own driver.

It builds for `wasm32-unknown-unknown` (Cloudflare Workers) with no feature flag and
no C compiler: the crypto is RustCrypto (`sha2`, `subtle`), and the random source is
`getrandom`, which uses `crypto.getRandomValues` on that target.

## What it guarantees

- **192 random bits.** A new token is the prefix and 24 random bytes in base64url
  (RFC 4648, section 5, no padding): exactly 32 characters.
- **Only the digest is stored:** the SHA-256 of the full token text, prefix included,
  as a 32-byte BLOB. This is safe **only because the token is random**: 192 bits cannot
  be guessed, so a leaked digest gives nothing. Never store a password or another
  secret that a person chose this way; it needs a slow, salted hash.
- **Shape first.** Anything that is not the prefix and exactly 32 base64url characters
  is refused before a hash or a database lookup. The length is checked first, so a
  long input costs nothing.
- **Compare after the lookup.** The digest of the row that the lookup found is compared
  again with `subtle`, in constant time.
- **One token per request.** `Authorization: Bearer` and `X-API-Key` are read; two
  different tokens in one request are refused.
- **Shown once.** `NewToken` has no `Debug`, `Display`, `Clone` or serialization. Only
  `NewToken::reveal` gives the text. No error and no `Debug` output holds a token, a
  digest, a principal or a bound SQL value.
- **Limits that hold under load.** The limit of active tokens of a principal is counted
  inside the insert, so requests at the same time cannot pass it.
- **A replace cannot lose a race.** `Replace { newest_seen }` inserts the new token and
  revokes the older ones in one batch, only while the newest active token is the one
  that the owner saw (`None`: no active token). Else it stores nothing and revokes
  nothing. Of two replaces of one page at the same time, one stores its token and the
  other gets "no row"; no shown token is ever revoked by the other request.
- **Revoke is scoped.** A revoke needs the id **and** the principal, so one account
  cannot revoke the token of another. A revoked token is never found and never touched.
- **A token can do only what it was given.** A token holds a set of permissions, with
  names that the product chooses. A new token has the ones of its create; an imported
  token and a token from before 0.7.0 have none. A stored text that is damaged gives no
  permission at all, not the good part of it. Only the id **and** the principal together
  change them, and never on a revoked token.
- **"Last used" costs at most one write an hour** (a host setting, `TouchInterval`), also
  when requests run at the same time.
- **Import.** A digest that another system made with the same rule (SHA-256 of the full
  token text, stored as lower-case hex) is imported with `TokenDigest::from_hex`. A
  second run changes nothing. An old token keeps working only when it has exactly the
  shape of the `TokenFormat`: its prefix, then exactly 32 base64url characters
  (`A`–`Z`, `a`–`z`, `0`–`9`, `-`, `_`). Any other length or alphabet is refused before
  the lookup, so such a token never signs in, even when its digest is imported.
- **`now` must be Unix seconds**; milliseconds are refused (`LATEST_UNIX_SECONDS`).

## Use it in a Worker with D1

D1 has no interactive transaction: each statement or `batch` is one atomic unit, and
other requests run between units. The contract is built for that. The `sql` module has
every statement as a constant (numbered parameters `?1`, `?2`, ...) and a builder that
returns it with its parameters in order. In a Worker,
[`worker-host`](../worker-host/README.md) (feature `api-tokens`) runs the statements, and
its `caller` does steps 5 and 6, and `Caller::answer` the step of "Permissions". An adapter of your own:
`Integer` binds as a JavaScript number (all integers are below 2^53), `Text` as a
string, `Blob` as a `Uint8Array`. D1 returns a BLOB column as an array of numbers; a
`Vec<u8>` field read with `serde` accepts it.

1. **Schema.** Put `sql::SCHEMA` in a D1 migration. For a database of an earlier
   release, see "Update a database of 0.6.0".
2. **Format.** `let format = TokenFormat::new("app_live_")?;` once per app. Choose a
   prefix that names the app and the kind of key, so that people and secret scanners can
   tell a leaked token. Never change it: tokens with another prefix stop working.
3. **Time.** Every `now` is Unix **seconds**: on a Worker
   `let now = (js_sys::Date::now() / 1000.0).floor() as i64;`.
4. **Create** (`POST` of the signed-in owner, after the same-origin and CSRF checks).
   `let token = format.generate()?;` then
   `let may = Permissions::new(["read"])?;` and
   `let create = sql::create(app, principal, &token, name, &may, CreateMode::AtMost(10), now)?;`
   and run `db.batch(create.statements())` as **one** batch. Take `principal` from the
   session, never from the form, as its canonical value (see "What the host must do
   itself"). Give the `id` values of the rows of **each** result, in order, to
   `create.stored_id(&ids)?` (it reads result 0, for both modes, and refuses a list
   with another number of results). `Some(id)`: show `token.reveal()` once, with "Copy
   it now; it is not shown again" and `Cache-Control: no-store`. `None`: the limit is
   reached; show that, and never show the token.

   **One key per principal** ("regenerate"): `CreateMode::Replace { newest_seen }`,
   with `newest_seen` the `id` of the newest active token that the page showed (the
   first row of step 7 with `revoked_at` `NULL`, sent back in a hidden form field), or
   `None` when the page showed no active token. `stored_id` gives `None`: the keys
   changed since the page was shown (another tab, another device); this batch stored
   nothing and revoked nothing. Show the list again, and never show the token. The new
   token has the permissions of this create; nothing is copied from the old one. The
   field needs no secrecy: it only refuses a stale page of the same principal.

   **An unknown outcome** (the batch failed, timed out, or its reply was lost): the
   batch may have stored the token (and, for a replace, revoked the older ones). Do not
   retry it: a second run of the same batch gives **no row and no error** (the limit or
   the guard now refuses), so "no row" then means "maybe stored", never "nothing
   changed". Ask instead: run `create.find_new()` as one statement and read it with
   `create.found_new_id(&ids)?`. It finds the token by the digest of the token that
   the host made, which no other request has. `Some(id)`: stored and active; show the
   token that the host still holds, once. `None`: not stored (or revoked since); show
   no token, and show the list with "Your keys may have changed". If that lookup fails
   too, show no token, say that the key was maybe created, and show the list: the
   owner revokes the key with that name and hint.
5. **Check a request.** `let presented = format.from_headers(authorization, x_api_key)?;`
   with the raw header values. `Err`: 401. `Ok(None)`: no token (use the session, or
   401). `Ok(Some(p))`: `let find = sql::find_active(app, &p)?;` run `find.statement()`
   as one statement. No row: 401. One row: `find.accepted(FoundRow { id, principal,
   name, digest, last_used_at, permissions })?` gives the `ActiveToken`; act for
   `active.principal()`, and only after `active.allows("…")` for what the request does
   (see "Permissions").
6. **Touch.** `if let Some(s) = sql::touch(app, &active, TouchInterval::default(), now)?`
   run `s` as one statement, after the reply or with `ctx.wait_until`. Its failure need
   not fail the request.
7. **List.** `sql::list(app, principal)?` returns `id`, `name`, `hint`, `created_at`,
   `last_used_at`, `revoked_at`, `permissions`, newest first. Show the hint, never a
   digest. Read the last column with `Permissions::from_stored(text)` and show its
   `names()`.
8. **Revoke** (`POST`, same-origin and CSRF checks). `sql::revoke(app, principal, id,
   now)?` with the `id` of the form and the `principal` of the session; one changed row
   means revoked. `sql::revoke_all(app, principal, now)?` revokes every token, for
   example when the account is closed or "sign out everywhere".
9. **Import** (a one-time job). Import only the rows that are **active** in the old
   system: the import has no revoked state, so a revoked row would become active. Map
   each old principal to the canonical principal of the session (the user id, or the
   trimmed lower-case email address); a row with another spelling is a token that its
   owner cannot list, revoke or end with "sign out everywhere". Import only tokens of
   the exact shape of "Import" above; give the owners of other tokens new ones. For
   each row: `sql::import(app, principal, &TokenDigest::from_hex(hex)?,
   &format.hint(shown)?, name, created_at)?`, one statement each. `format.hint` takes
   the prefix and at most 4 characters, as the old system showed them (the prefix alone
   if it kept none). The job can run again: a stored digest changes nothing. A token
   that the old system revokes after the import stays active here: stop revokes in the
   old system during the switch, or revoke the row here with `sql::revoke` and the `id`
   that the import returned. An imported token has no permission until step 10.
10. **Change permissions** (`POST`, same-origin and CSRF checks).
   `sql::set_permissions(app, principal, id, &may)?` with the `id` of the form and the
   `principal` of the session. `may` is the whole new set, not an addition. One changed
   row: done. No changed row: nothing was changed (the token is revoked, unknown or of
   another principal); show the list again.

Every refusal of step 5 gives one reply: 401 with `WWW-Authenticate: Bearer
error="invalid_token"` (RFC 6750) and one neutral message.

`examples/api-tokens-sqlite` runs every statement on real SQLite as separate units, as on
D1, with interleaved requests: two replaces of one page at the same time, a stale page,
a second run of one replace batch, creates against the limit,
revoke against use, touches at the same time, import twice, and the migration of a
database that 0.6.0 made.

## Permissions

The product chooses the names, for example `read`, `write`, `publish` or `site:blog`. The
crate knows none of them. A name is 1 to 64 bytes of `a`–`z`, `0`–`9`, `-`, `_` and `:`,
and a token has at most 32. `Permissions::new` refuses everything else.

**A name is only a name.** This can be different from what you expect:

- `write` does **not** include `read`. A token that must do both has both names.
- There is no wildcard. `site` does not include `site:blog`, and `*` is no name.

The crate stores the names and answers `allows`. It stops nothing by itself: the host
must ask before each action.

**In a Cloudflare Worker with `agent-surface`, write no step of your own.** `Caller::answer` of
[`worker-host`](../worker-host/README.md) is this step, and needs only your `permission_of`.

On another host, the step is between `decide` (step 4 of the README of `agent-surface`) and
`Registry::handle`, for REST, MCP and A2A together. `Backend` is the type of the product's
backend:

```rust
use agent_surface::{Access, Admission, Answer, Context, Request};
use api_tokens::sql::ActiveToken;

/// The permission that each token tool needs. No answer: no token runs it.
fn permission_of(tool: &str) -> Option<&'static str> {
    match tool {
        "save_item" | "rename_item" => Some("write"),
        _ => None,
    }
}

/// `None`: the token has the permission `needed`. Else the value of
/// `WWW-Authenticate` that says what is missing (RFC 6750, section 3).
fn refusal(token: &ActiveToken, needed: Option<&str>) -> Option<String> {
    const MISSING: &str = "Bearer error=\"insufficient_scope\"";
    match needed {
        Some(name) if token.allows(name) => None,
        Some(name) => Some(format!("{MISSING}, scope=\"{name}\"")),
        None => Some(MISSING.to_owned()),
    }
}

/// Runs the request for the caller that `decide` gave (`agent-surface`,
/// step 4). `token` is `Some` only for an active token.
async fn answer(
    backend: &Backend,
    request: &Request,
    mut admission: Admission,
    token: Option<&ActiveToken>,
) -> Option<Answer> {
    let tool = REGISTRY.target(request);
    let tool = tool.filter(|tool| tool.access != Access::Public);
    let refused = match (token, tool) {
        (Some(token), Some(tool)) => refusal(token, permission_of(tool.name)),
        _ => None,
    };
    if refused.is_some() {
        admission = Admission::Forbidden;
    }
    let cx = Context {
        backend,
        admission: &admission,
        allowed_origins: &[],
    };
    let mut answer = REGISTRY.handle(request, &cx).await?;
    // Another mistake, like a wrong protocol version, can answer first.
    if let Some(challenge) = refused.filter(|_| answer.response.status == 403) {
        answer.response = answer.response.header("www-authenticate", challenge);
    }
    Some(answer)
}
```

The three answers are a 403. The header `WWW-Authenticate` names the missing permission
(RFC 6750: `insufficient_scope`); the text of the body does not name it. A tool with
`Access::Public` needs no token, and stays usable with every active token.

`permission_of` has no answer for a tool that it does not know, and then **no** token runs
this tool. So a new tool that somebody forgets is closed, not open. This test finds it
before a user does:

```rust
#[test]
fn every_token_tool_has_a_permission() {
    for tool in REGISTRY.tools {
        let public = tool.access == Access::Public;
        assert!(
            public || permission_of(tool.name).is_some(),
            "{}",
            tool.name
        );
    }
}
```

`tests/readme_host` of `agent-surface` compiles and runs both blocks. Ask `allows` also in
each route of the host that is not a tool, such as a file download.

## Update a database of 0.6.0

Every release from 0.2.0 to 0.6.0 has the same table.

1. Add `sql::MIGRATION_0_7` as a new D1 migration, and apply it **before** you deploy the
   program with 0.7.0. The old program works on the new table. The new program does not
   work on the old table: each lookup, create and list fails, and no token signs in.
2. **After the migration no token has a permission.** With the check of "Permissions" in
   the program, each token that is in use gets a 403 until its owner gives it one. Before
   you deploy, decide who gets what: let each owner do it on the page of the tokens
   (step 10), or run `sql::set_permissions` one time for the tokens that you know. Tell
   the owners.
3. **Do not run 0.6.0 again after the first token with limited permissions exists.** The old
   program does not know the column: with it, a token that may only read can do everything, and
   nothing says so. In a gradual deployment, create no limited token before the old version has
   no more traffic. If you must go back to 0.6.0, first revoke each token that may not do
   everything (`sql::revoke`).

`MIGRATION_0_7` is one statement, `ALTER TABLE … ADD COLUMN`. A second run fails with
"duplicate column name" and changes nothing: every token and every permission stays. The
same is true for a database that `SCHEMA` of 0.7.0 made. `SCHEMA` does not replace the
migration: it does not change a table that exists.

## What the host must do itself

- Authenticate the owner (for example with `passwordless-auth`) before create, list and
  revoke; check the origin and the CSRF state of each form; take the principal from the
  session.
- Use one canonical principal for each person, the same value in the session, the
  create, the list, the revoke and the import. The crate compares it byte for byte:
  `Person@Example.com` and `person@example.com` are two principals, and a revoke of one
  leaves the tokens of the other active. Best is an opaque user id that never changes;
  else the email address, trimmed and in lower case.
- Run each statement as one unit and each batch as one D1 `batch` (or one SQLite
  transaction); never split the replace batch.
- Decide which permission each tool and each route needs, and ask `ActiveToken::allows`
  before it runs (see "Permissions"). The crate stops nothing by itself.
- Accept only the permissions that the product knows when they come from a form:
  `Permissions::new` checks the shape of a name, not its meaning.
- Let only a signed-in person create a token and change permissions, never a request with
  an API token. Else a token that may only read makes itself a token that may write.
- Write the column `permissions` only through the crate. Another order of the names or a
  second space makes the text damaged, and the token then has no permission.
- Rate-limit requests per client and per token in front of the Worker. A wrong token
  costs one lookup. With the `rate-limit` crate, give the result of `from_headers` to
  `admit` as it is (its README, step 4): one parser then decides "token or not" for the
  limit and for the authentication.
- Log no token, no `Authorization` or `X-API-Key` header and no digest.
- Delete old revoked rows if the table must stay small; the crate never deletes.

## Risks you accept

1. **A request that found its token just before a revoke finishes.** D1 has no lock
   between the lookup and the work of the request, so a revoke protects the requests that
   start after it commits. The same is true for a change of permissions.
2. **A token is a bearer credential** until it is revoked: anyone who holds it acts for
   its principal, from any client. It has no expiry. Logs, shell history, CI settings and
   chat expose tokens; the prefix helps secret scanners find them.
3. **A plain SHA-256 is safe only for random tokens.** An imported digest is as strong
   as the token that the other system made. The import trusts that it made 192 random
   bits with the same rule; the crate cannot check it.
4. **An import can pass the limit.** It inserts without the limit, so a principal can have
   more active tokens than `CreateMode::AtMost` allows; new tokens are then refused until
   some are revoked (or a replace).
5. **A digest is unique in the whole table.** An import of a digest that is already
   stored for another app or principal changes nothing and moves nothing; the job sees
   "no row" and must report it.
6. **The hint shows 24 of the 192 bits.** The rest (168 bits) still cannot be guessed.
7. **A replace refuses a stale page.** When the tokens of the principal changed after
   the page was shown, the replace stores nothing; the owner must load the list again.
   A second run of the same batch (after a lost reply) gives "no row" and no error,
   although the first run may have stored the token and revoked the older ones: follow
   "An unknown outcome" in step 4 (`find_new`), never "nothing changed".
8. **"Last used" is approximate:** within one `TouchInterval`, and from the clock of the
   Worker.
9. **The last change of permissions wins.** `set_permissions` writes the whole set. An old
   page in another tab can give back a permission that the owner removed after that page
   was shown.
10. **A damaged permission text looks like "no permission".** The token signs in and may
   do nothing, and no error says why. The owner sets the permissions again.

## Build, test, size

- `cargo test -p api-tokens -p api-tokens-sqlite`
- `cargo clippy -p api-tokens --lib --target wasm32-unknown-unknown -- -D warnings`
- Measured 2026-12-22, local, Rust 1.99, release with LTO and `opt-level = 3`, no
  `wasm-opt`: a `cdylib` that calls every builder is 64 KB raw, 23 KB gzip, against
  0.3 KB for an empty one. Most of it is the formatting and allocation code of `std`,
  which a Worker build already has. The size inside a Worker and the CPU time on a
  deployed Worker are not measured yet.
