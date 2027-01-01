//! The code of README step 4, here and in `rate-limit`, compiled and run against `api-tokens` and
//! `rate-limit` with a fake store and a fake counter. Every case goes
//! through REST and through MCP `tools/call`. A test keeps the README
//! block equal to the marked code of this file, so the sample cannot drift.
#![allow(clippy::unwrap_used, missing_docs)]

#[path = "../common/mod.rs"]
mod common;
mod counter;
mod permissions;
mod store;

use agent_surface::{Answer, Context, Request};
use api_tokens::{NewToken, Permissions};
use common::registry::{Catalog, Memory};
use common::{REGISTRY, block_on, call, json_request};
use counter::Fake;
use rate_limit::{Level, Levels, OnFailure, Period};
use serde_json::json;
use store::{Store, StoreError};

/// The app of the tokens, as in `api_tokens::sql`.
const APP: &str = "app-a";

/// The levels of the rate-limit README, step 2.
const LEVELS: Levels = Levels {
    outer: Level::new("RATE_LIMIT_OUTER", 300, Period::Sixty, OnFailure::Allow),
    anonymous: Level::new("RATE_LIMIT_ANONYMOUS", 20, Period::Ten, OnFailure::Refuse),
    token: Level::new("RATE_LIMIT_TOKEN", 100, Period::Sixty, OnFailure::Refuse),
};

// README of rate-limit, step 4: begin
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
// README of rate-limit, step 4: end

// README step 4: begin
use agent_surface::Admission;

/// The challenge for a token that is malformed, unknown or revoked.
const INVALID_TOKEN: &str = "Bearer error=\"invalid_token\"";

/// The `Admission` for `handle` and, for a token, its row. `Err`: the lookup
/// failed; answer 503 yourself.
fn decide(
    admitted: Result<Admitted<ActiveToken>, Denied<StoreError>>,
) -> Result<(Admission, Option<ActiveToken>), StoreError> {
    Ok(match admitted {
        Ok(Admitted::Anonymous) => (Admission::Anonymous, None),
        Ok(Admitted::Token(active)) => (Admission::Allowed, Some(active)),
        Err(Denied::Limited(refusal)) => {
            let retry_after_secs = refusal.retry_after_secs();
            (Admission::RateLimited { retry_after_secs }, None)
        }
        Err(Denied::UnknownToken) => {
            let challenge = INVALID_TOKEN.to_owned();
            (Admission::Unauthorized { challenge }, None)
        }
        Err(Denied::Lookup(error)) => return Err(error),
    })
}
// README step 4: end

/// The two steps together: who sends a request with these headers.
async fn caller(
    counter: &impl Counter,
    store: &Store,
    format: &TokenFormat,
    address: Option<&str>,
    authorization: Option<&str>,
    x_api_key: Option<&str>,
) -> Result<(Admission, Option<ActiveToken>), StoreError> {
    decide(admit_request(counter, store, format, address, authorization, x_api_key).await)
}

/// The store with an active and a revoked token of `user-1`.
struct Tokens {
    format: TokenFormat,
    store: Store,
    active: NewToken,
    revoked: NewToken,
}

fn tokens() -> Tokens {
    let format = TokenFormat::new("app_live_").unwrap();
    let store = Store::default();
    let active = format.generate().unwrap();
    let revoked = format.generate().unwrap();
    store.insert(APP, "user-1", &active, &Permissions::default(), false);
    store.insert(APP, "user-1", &revoked, &Permissions::default(), true);
    Tokens {
        format,
        store,
        active,
        revoked,
    }
}

/// The host of one request: `caller`, then `handle` with its admission.
fn send(t: &Tokens, counter: &Fake, req: &Request) -> (Answer, Option<String>) {
    let (admission, active) = block_on(caller(
        counter,
        &t.store,
        &t.format,
        Some("203.0.113.7"),
        req.header("authorization"),
        req.header("x-api-key"),
    ))
    .unwrap();
    let memory = Memory::new(5);
    let backend: &dyn Catalog = &memory;
    let cx = Context {
        backend,
        admission: &admission,
        allowed_origins: &[],
    };
    let answer = block_on(REGISTRY.handle(req, &cx)).unwrap();
    (answer, active.map(|a| a.principal().to_owned()))
}

/// `save_item` (a token tool) through REST and through MCP, with this header.
fn both(authorization: Option<&str>) -> [Request; 2] {
    let item = json!({ "id": 9, "slug": "plane", "title": "Plane", "tags": [] });
    let rest = json_request("POST", "/api/v1/items", &item);
    let mcp = call("save_item", item);
    [rest, mcp].map(|r| match authorization {
        Some(value) => r.with_header("Authorization", value),
        None => r,
    })
}

fn status_and_challenge(answer: &Answer) -> (u16, Option<&str>) {
    let res = &answer.response;
    (res.status, res.header_value("www-authenticate"))
}

#[test]
fn an_anonymous_caller_runs_public_tools_and_gets_the_service_challenge() {
    let t = tokens();
    let challenge = Some(REGISTRY.service.token.challenge);
    for req in both(None) {
        let (answer, who) = send(&t, &Fake::default(), &req);
        assert_eq!(status_and_challenge(&answer), (401, challenge));
        assert_eq!(who, None);
    }
    let public = [
        Request::new("GET", common::ORIGIN, "/api/v1/tags"),
        call("list_tags", json!({})),
    ];
    for req in public {
        assert_eq!(send(&t, &Fake::default(), &req).0.response.status, 200);
    }
}

#[test]
fn an_active_key_runs_the_token_tool() {
    let t = tokens();
    let bearer = format!("Bearer {}", t.active.reveal());
    let [rest, mcp] = both(Some(&bearer));
    let (answer, who) = send(&t, &Fake::default(), &rest);
    assert_eq!(
        (answer.response.status, who.as_deref()),
        (201, Some("user-1"))
    );
    let (answer, _) = send(&t, &Fake::default(), &mcp);
    let v: serde_json::Value = serde_json::from_slice(&answer.response.body).unwrap();
    assert_eq!(answer.response.status, 200);
    assert_eq!(v["result"]["structuredContent"]["created"], true);
    // X-API-Key is read too.
    let key = json_request(
        "POST",
        "/api/v1/items",
        &json!({ "id": 9, "slug": "p", "title": "P", "tags": [] }),
    )
    .with_header("X-API-Key", t.active.reveal());
    assert_eq!(send(&t, &Fake::default(), &key).0.response.status, 201);
}

#[test]
fn a_revoked_or_malformed_key_is_an_invalid_token() {
    let t = tokens();
    let revoked = format!("Bearer {}", t.revoked.reveal());
    let malformed = tokens();
    for (t, header) in [
        (&t, revoked.as_str()),
        (&malformed, "Bearer short"),
        (&malformed, "Bearer"),
    ] {
        for req in both(Some(header)) {
            let (answer, who) = send(t, &Fake::default(), &req);
            assert_eq!(status_and_challenge(&answer), (401, Some(INVALID_TOKEN)));
            assert_eq!(who, None);
        }
    }
    assert_eq!(
        malformed.store.lookups(),
        0,
        "a malformed key is never looked up"
    );
    // A malformed key is refused for a public tool too.
    let req = Request::new("GET", common::ORIGIN, "/api/v1/tags")
        .with_header("Authorization", "Bearer short");
    assert_eq!(send(&t, &Fake::default(), &req).0.response.status, 401);
}

#[test]
fn over_the_outer_or_the_token_limit_is_a_429() {
    let t = tokens();
    let bearer = format!("Bearer {}", t.active.reveal());
    for level in ["RATE_LIMIT_OUTER", "RATE_LIMIT_TOKEN"] {
        for req in both(Some(&bearer)) {
            let (answer, _) = send(&t, &Fake::over(level), &req);
            let res = &answer.response;
            assert_eq!(
                (res.status, res.header_value("retry-after")),
                (429, Some("60")),
                "{level}"
            );
        }
    }
}

#[test]
fn a_store_failure_is_an_error_for_the_host() {
    let mut t = tokens();
    t.store.failing = true;
    let bearer = format!("Bearer {}", t.active.reveal());
    let outcome = block_on(caller(
        &Fake::default(),
        &t.store,
        &t.format,
        None,
        Some(&bearer),
        None,
    ));
    assert!(matches!(outcome, Err(StoreError::Database)));
}

#[test]
fn the_readmes_show_this_code() {
    let source = include_str!("main.rs");
    let rate_limit = include_str!("../../../rate-limit/README.md");
    for (mark, readme) in [
        ("README step 4", include_str!("../../README.md")),
        ("README of rate-limit, step 4", rate_limit),
    ] {
        let begin = format!("// {mark}: begin\n");
        let start = source.find(&begin).unwrap() + begin.len();
        let stop = source.find(&format!("// {mark}: end\n")).unwrap();
        // The README block sits in a numbered list: 3 spaces of indentation.
        let lines = readme.lines();
        let lines = lines.map(|line| line.strip_prefix("   ").unwrap_or(line).to_owned() + "\n");
        let code = format!("```rust\n{}```\n", &source[start..stop]);
        assert!(lines.collect::<String>().contains(&code), "{mark} differs");
    }
}
