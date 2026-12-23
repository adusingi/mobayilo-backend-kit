---
type: Guide
title: rate-limit
description: Rate limits per caller for Rust and Cloudflare Workers — the client key from a trusted address (IPv6 cut to /64), the network key (IPv6 cut to /48), levels for outer, anonymous and token callers, one fixed order of checks, a choice per level for a counter failure, and a refusal with Retry-After; the counter is the host's, for example the Cloudflare rate-limit binding.
tags: [rust, rate-limit, cloudflare-workers, d1, security]
---

# rate-limit

Maintained by adusingi. AI tools wrote much of the code.

Rate limits per caller. The crate decides which key is counted at which level, and in
which order. The count itself is outside the crate: the host gives a `Counter`, for
example a few lines over the Cloudflare rate-limit binding. The crate is pure (no I/O,
no dependency) and builds for `wasm32-unknown-unknown`.

Why the binding: it needs no database write and no extra network call per request. A D1
write per request uses the 100 000 daily row writes of the Workers Free plan, and a
Durable Object has 100 000 daily requests on that plan. The cost: the count is
approximate and separate for each Cloudflare location. Exact limits, for example the
sign-in emails, stay in SQL (`passwordless-auth`).

## What it guarantees

- **One order, in one function.** `admit` counts the client at the outer level first.
  A refusal there stops the request before the token lookup runs, so a refused request
  costs no database read. Without a token it counts the client at the anonymous level.
  With a token it runs the host's lookup: a found token is counted at the token level;
  a token that is not found is `Denied::UnknownToken` (401), never the anonymous level.
  A malformed token is `Denied::UnknownToken` too, after the outer level and without a
  lookup.
- **No token text in the crate.** `admit` takes what the host's parser gave (for example
  `TokenFormat::from_headers` of `api-tokens`), and gives the parsed token to the lookup.
- **One limit, the same rule.** `check_client` counts the client at one level, for a
  route with no token. It and `admit` share one internal check, so a counter failure
  means the same at every level of both.
- **Client keys.** `ClientKey::from_address` takes the address text that the host
  trusts. IPv4 stays as it is (`client:203.0.113.7`). IPv6 is cut to its /64
  (`client:2001:db8:1:2::/64`), in its canonical text, so every spelling of one prefix
  gives one key. IPv4 inside IPv6 (`::ffff:203.0.113.7`) is the IPv4 key. A missing or
  invalid address (empty, with a zone, a port, spaces, a list, longer than 45 bytes)
  gives the one shared key `client:unknown`, which is stricter.
- **Kinds never share a counter.** A client key starts with `client:`, a token key
  with `token:` and a network key with `network:`, so no two of them are equal.
- **Network keys.** `NetworkKey::from_address` takes the same address text and gives
  the network of the client, for a limit of a whole network (for example the network
  limit of the send limits of `passwordless-auth`). IPv6 is cut to its /48
  (`network:2001:db8:1::/48`), so the 65 536 /64 clients of one /48 share it. IPv4,
  also inside IPv6, stays whole (`network:203.0.113.7`): a cut of IPv4 would put the
  customers of other providers together. A missing or invalid address gives the one
  shared key `network:unknown`. A network key starts with `network:`, so it is never
  equal to a client key, also for one IPv4 address. `check_network` counts it at one
  level (`Key::Network`), with the same failure rule as `check_client`.
- **A counter failure is the host's choice per level.** `Level::new` needs an
  `OnFailure` (`Allow` or `Refuse`); there is no default.
- **One refusal.** `Refusal` gives the level name and the seconds for `Retry-After`:
  the period of the level (10 or 60), the longest wait until a new period starts. The
  binding answers only yes or no, so there is no "remaining" number.
- **A level is checked at build time** when it is a `const`: `Level::new` refuses an
  empty name and a limit of zero, and `Period` has only the two periods of the binding.

## Use it in a Worker with D1

1. **Bindings.** One rate-limit binding per level in `wrangler.jsonc`, each with its
   own `namespace_id` (two bindings with the same id share counts). Wrangler 4.36.0 or
   later.

   ```jsonc
   "ratelimits": [
     { "name": "RATE_LIMIT_OUTER", "namespace_id": "1001", "simple": { "limit": 300, "period": 60 } },
     { "name": "RATE_LIMIT_ANONYMOUS", "namespace_id": "1002", "simple": { "limit": 20, "period": 10 } },
     { "name": "RATE_LIMIT_TOKEN", "namespace_id": "1003", "simple": { "limit": 100, "period": 60 } }
   ]
   ```

2. **Levels.** The same names, limits and periods as a `const`, and the choice for a
   counter failure at each level:

   ```rust
   use rate_limit::{Level, Levels, OnFailure, Period};

   const LEVELS: Levels = Levels {
       outer: Level::new("RATE_LIMIT_OUTER", 300, Period::Sixty, OnFailure::Allow),
       anonymous: Level::new("RATE_LIMIT_ANONYMOUS", 20, Period::Ten, OnFailure::Refuse),
       token: Level::new("RATE_LIMIT_TOKEN", 100, Period::Sixty, OnFailure::Refuse),
   };
   ```

3. **The adapter** (the `worker` crate, 0.9). Each level is counted by the binding of
   its name. It logs the level name only, never the key (an address is personal data).

   ```rust
   use rate_limit::{Count, Counter, Key, Level};
   use worker::Env;

   /// Counts each level with the rate-limit binding of the same name.
   struct Bindings<'a>(&'a Env);

   impl Counter for Bindings<'_> {
       async fn count(&self, level: &Level, key: Key<'_>) -> Count {
           let Ok(binding) = self.0.rate_limiter(level.name()) else {
               worker::console_error!("rate limit: no binding {}", level.name());
               return Count::Failed;
           };
           match binding.limit(key.as_str().to_owned()).await {
               Ok(outcome) if outcome.success => Count::Within,
               Ok(_) => Count::Over,
               Err(_) => {
                   worker::console_error!("rate limit: {} failed", level.name());
                   Count::Failed
               }
           }
       }
   }
   ```

4. **Each request.** Parse the token with `api-tokens` and give the parse result to
   `admit` as it is: the crate never sees the text of a token. Run the D1 lookup only
   in the closure, not before. The key of a found token is its row id, never the
   secret.

   ```rust
   use api_tokens::sql::{self, ActiveToken};
   use api_tokens::{PresentedToken, TokenFormat};
   use rate_limit::{Admitted, ClientKey, Counter, Denied, TokenKey, admit};

   /// The lookup of `admit`: the active token of this app with this digest.
   async fn find_token(
       store: &Store,
       presented: PresentedToken,
   ) -> Result<Option<(TokenKey, ActiveToken)>, StoreError> {
       let find = sql::find_active(APP, &presented)?;
       let Some(row) = store.first_row(&find.statement()).await? else {
           return Ok(None);
       };
       let active = find.accepted(row)?;
       Ok(Some((TokenKey::new(&active.id().to_string()), active)))
   }

   /// The checks of one request, from the raw values of its headers.
   async fn admit_request(
       counter: &impl Counter,
       store: &Store,
       format: &TokenFormat,
       address: Option<&str>,
       authorization: Option<&str>,
       x_api_key: Option<&str>,
   ) -> Result<Admitted<ActiveToken>, Denied<StoreError>> {
       let client = ClientKey::from_address(address);
       let presented = format.from_headers(authorization, x_api_key);
       admit(counter, &LEVELS, &client, presented, async |token| {
           find_token(store, token).await
       })
       .await
   }
   ```

   On a Worker, `address` is the value of `CF-Connecting-IP`, and `authorization` and
   `x_api_key` are the raw values of `Authorization` and `X-API-Key`
   (`req.headers().get(..)?`). `counter` is `Bindings(&env)` of step 3. `format` is the
   `TokenFormat` of `api-tokens`, made once, and `APP` is the app of its rows. `Store`
   is the host's D1 adapter: `first_row` runs one statement with the bindings of the
   `api-tokens` README and reads the first row as `FoundRow` (`Ok(None)`: no row). Its
   error type needs `From<api_tokens::Error>`.

   Never write `format.from_headers(..)?` before `admit`. A malformed token then
   returns before the outer level, and a flood of them is never limited. Give the
   `Result` itself: `admit` counts the client at the outer level, then answers
   `Denied::UnknownToken`.

   `tests/readme_api_tokens` compiles this code and runs it against `api-tokens` with a
   fake store, and checks that this block is equal to it. An active token is counted at
   the token level by its row id. A revoked token and a token of another app are
   `Denied::UnknownToken`. `bearer` in any case and `X-API-Key` reach the token level.
   A malformed header is counted at the outer level and never looked up.

5. **The answer.**

   | Outcome | Answer |
   | --- | --- |
   | `Ok(Admitted::Anonymous)` | Continue as an anonymous caller. |
   | `Ok(Admitted::Token(active))` | Continue as `active.principal()`; then `api_tokens::sql::touch`. |
   | `Err(Denied::Limited(refusal))` | `429`, `Retry-After: refusal.retry_after_secs()`, one neutral body. |
   | `Err(Denied::UnknownToken)` | `401`, `WWW-Authenticate: Bearer error="invalid_token"`: a malformed, unknown or revoked token, or a token of another app. |
   | `Err(Denied::Lookup(error))` | `503`; log the step, not the token. |

6. **Exact limits stay in SQL.** Limits that must hold across locations, for example
   emails per address, are the send limits of `passwordless-auth` in D1. Use
   `client.as_str()` as their client identifier too, so both limits see one client.

## A route with one limit and no token

A web page or the sign-in form needs one limit per client and has no token. Use
`check_client` with a level of its own (and its own binding):

```rust
const SIGN_IN_FORM: Level = Level::new("RATE_LIMIT_SIGN_IN", 10, Period::Sixty, OnFailure::Refuse);

let client = ClientKey::from_address(req.headers().get("cf-connecting-ip")?.as_deref());
if let Err(refusal) = check_client(&Bindings(&env), &SIGN_IN_FORM, &client).await {
    // 429 with `Retry-After: refusal.retry_after_secs()`, as in step 5.
}
```

A form that sends an email to an address that the visitor chose also needs a limit of
the whole network, because one IPv6 /48 holds 65 536 client keys. Count it after the
client, with a level and a binding of its own:

```rust
const SIGN_IN_NETWORK: Level =
    Level::new("RATE_LIMIT_SIGN_IN_NETWORK", 20, Period::Sixty, OnFailure::Refuse);

let address = req.headers().get("cf-connecting-ip")?;
let client = ClientKey::from_address(address.as_deref());
let network = NetworkKey::from_address(address.as_deref());
let counter = Bindings(&env);
let limited = match check_client(&counter, &SIGN_IN_FORM, &client).await {
    Ok(()) => check_network(&counter, &SIGN_IN_NETWORK, &network).await,
    Err(refusal) => Err(refusal),
};
```

Use `admit` instead on every route that accepts a token, also when most callers send
none. Only `admit` keeps the outer level before the lookup, and only it refuses a
presented token that is not found (401) instead of counting it as anonymous. Do not
build that order from `check_client` calls.

## What the host must do itself

- Pass the address that the platform sets and the client cannot: `CF-Connecting-IP` on
  Cloudflare. On another platform, use the address of its proxy, never a header that the
  client sends.
- Keep each `Level` equal to its binding (`name`, `simple.limit`, `simple.period`), with
  a separate `namespace_id` per binding. The crate cannot read the binding settings.
- Choose `OnFailure` for each level. `Allow` turns that limit off while the counter
  fails; `Refuse` turns the route off.
- Use one parser to decide "token or not", for the limit and for the authentication:
  the result of `from_headers` that goes to `admit` is the token that the lookup
  authenticates. Never read the headers again with other rules (for example only
  `Bearer ` with one space): a caller with a token then picks the anonymous level.
- Give the parse result itself to `admit`, never an `Ok` built after a `?`, so that a
  malformed token is counted at the outer level.
- Run the token lookup only inside the closure, and give a `TokenKey` from the token's
  stable id (or a digest), never from the secret: the counter receives the key. Check
  the app and the revoked state in the lookup (`api_tokens::sql::find_active` and
  `FindActive::accepted` do both).
- Call `admit` on every route that accepts a token, and `check_client` (with
  `check_network` for a limit of a whole network) on a route with no token. Answer each outcome as in step 5.
- Put a Cloudflare rate limiting rule (WAF) in front of the Worker for floods: a
  request that the Worker refuses still costs a Worker request.

## Risks you accept

1. **The limits are approximate and per location.** Counts are local to each Cloudflare
   location and update in the background, so a burst can pass the limit before the
   counts meet, and a caller served by N locations gets about N times the limit.
2. **IPv4 clients share keys.** Many users behind one NAT (offices, mobile carriers)
   are one client and are refused together.
3. **IPv6 gives many keys.** A /64 is one client, but one /48 holds 65 536 of them, so a
   caller with a large prefix gets the limit many times over. The outer level is a limit
   per client, not for the whole app. A limit per `NetworkKey` (/48) bounds such a
   caller, but it also counts every other user of that /48 (see the network limit of
   `passwordless-auth`, docs/risks.md, risk 11).
4. **A wrong address is one shared counter.** Without a valid address every request
   counts against `client:unknown`: if the host reads the wrong header, all users share
   one limit and are refused together. Under `wrangler dev` a `CF-Connecting-IP` that the
   client sends is passed through; on Cloudflare the edge sets it.
5. **Token guessing is bounded only by the outer level.** An unknown or malformed token
   is never counted at the token or anonymous level, so each client may present up to
   the outer limit of tokens per period. The tokens must be long random values.
6. **`OnFailure::Allow` turns the limit off** while the counter fails; `Refuse` turns
   the route off. Both last as long as the failure.
7. **`Retry-After` is the period**, not the exact reset time, which the binding does not
   give.

## Build, test, size

- `cargo test -p rate-limit`
- `cargo clippy -p rate-limit --lib --target wasm32-unknown-unknown -- -D warnings`
- Measured on 2026-12-22 under `wrangler dev` (wrangler 4.176.2, local) with the adapter
  of step 3 as it is and a token lookup without D1: the bindings refused at the limits (4th anonymous
  request with 3 per 10 s, 3rd token request with 2 per 60 s, 11th request with 10 per
  60 s at the outer level), with `Retry-After` 10 and 60, an unknown token gave 401, and
  a level without a binding refused (`OnFailure::Refuse`). The code of steps 2 and 4
  is compiled and run by `cargo test -p rate-limit` (`tests/readme_api_tokens`) against
  `api-tokens` with a fake store; it did not run against D1. `check_client` did not run
  under `wrangler dev` (it is the same internal check as the levels of `admit`).
- Wasm size (`worker-build --release` 0.9.0): that check Worker is 246 965 B raw,
  74 012 B gzip; the same Worker with one binding call and no crate is 222 837 B raw,
  67 442 B gzip. So the crate and the check code together add 24 KB raw, 6.6 KB gzip.
  CPU time on a deployed Worker is not measured; the crate work is one address parse and
  a few short strings per request.
