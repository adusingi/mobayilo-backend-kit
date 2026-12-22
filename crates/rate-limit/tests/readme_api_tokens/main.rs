//! The code of README steps 2 and 4, compiled and run against
//! `api-tokens` with a fake store that holds an active token, a revoked
//! token and a token of another app. A test keeps the README blocks equal
//! to the marked code of this file, so the sample cannot drift.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod store;
#[path = "../support/mod.rs"]
mod support;

use api_tokens::NewToken;
use rate_limit::Count;
use store::{Store, StoreError};
use support::{Fake, run};

/// The app of the tokens, as in `api_tokens::sql`.
const APP: &str = "app-a";

// README step 2: begin
use rate_limit::{Level, Levels, OnFailure, Period};

const LEVELS: Levels = Levels {
    outer: Level::new("RATE_LIMIT_OUTER", 300, Period::Sixty, OnFailure::Allow),
    anonymous: Level::new("RATE_LIMIT_ANONYMOUS", 20, Period::Ten, OnFailure::Refuse),
    token: Level::new("RATE_LIMIT_TOKEN", 100, Period::Sixty, OnFailure::Refuse),
};
// README step 2: end

// README step 4: begin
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
// README step 4: end

const ADDRESS: &str = "203.0.113.7";
const CLIENT: &str = "client:203.0.113.7";

/// The store with three tokens of `user-1`: active in [`APP`], revoked in
/// [`APP`], and active in another app. Returns them and the active id.
struct Tokens {
    format: TokenFormat,
    store: Store,
    active: NewToken,
    active_id: i64,
    revoked: NewToken,
    other_app: NewToken,
}

fn tokens() -> Tokens {
    let format = TokenFormat::new("app_live_").unwrap();
    let store = Store::default();
    let active = format.generate().unwrap();
    let revoked = format.generate().unwrap();
    let other_app = format.generate().unwrap();
    let active_id = store.insert(APP, "user-1", &active, false);
    store.insert(APP, "user-1", &revoked, true);
    store.insert("app-b", "user-1", &other_app, false);
    Tokens {
        format,
        store,
        active,
        active_id,
        revoked,
        other_app,
    }
}

type Outcome = Result<Admitted<ActiveToken>, Denied<StoreError>>;

fn request(fake: &Fake, t: &Tokens, authorization: Option<&str>, key: Option<&str>) -> Outcome {
    run(admit_request(
        fake,
        &t.store,
        &t.format,
        Some(ADDRESS),
        authorization,
        key,
    ))
}

fn principal(outcome: &Outcome) -> Option<&str> {
    match outcome {
        Ok(Admitted::Token(active)) => Some(active.principal()),
        _ => None,
    }
}

fn outer_only() -> Vec<(&'static str, String)> {
    vec![("RATE_LIMIT_OUTER", CLIENT.to_owned())]
}

#[test]
fn an_active_token_is_admitted_and_counted_by_its_row_id() {
    let t = tokens();
    let fake = Fake::default();
    let bearer = format!("Bearer {}", t.active.reveal());
    let outcome = request(&fake, &t, Some(&bearer), None);
    assert_eq!(principal(&outcome), Some("user-1"));
    let key = format!("token:{}", t.active_id);
    assert_eq!(
        fake.calls(),
        [
            ("RATE_LIMIT_OUTER", CLIENT.to_owned()),
            ("RATE_LIMIT_TOKEN", key)
        ]
    );
}

#[test]
fn every_header_form_of_api_tokens_reaches_the_token_level() {
    let t = tokens();
    let lower = format!("bearer {}", t.active.reveal());
    let upper = format!("BEARER  {}", t.active.reveal());
    for (authorization, key) in [
        (Some(lower.as_str()), None),
        (Some(upper.as_str()), None),
        (None, Some(t.active.reveal())),
        (Some("Basic dXNlcjpwYXNz"), Some(t.active.reveal())),
    ] {
        let fake = Fake::default();
        let outcome = request(&fake, &t, authorization, key);
        assert_eq!(principal(&outcome), Some("user-1"));
        assert_eq!(fake.calls()[1].0, "RATE_LIMIT_TOKEN");
    }
}

#[test]
fn a_revoked_token_and_a_token_of_another_app_are_unknown() {
    let t = tokens();
    for token in [&t.revoked, &t.other_app] {
        let fake = Fake::default();
        let outcome = request(&fake, &t, None, Some(token.reveal()));
        assert!(matches!(outcome, Err(Denied::UnknownToken)));
        assert_eq!(fake.calls(), outer_only());
    }
    assert_eq!(t.store.lookups(), 2);
}

#[test]
fn a_malformed_header_is_counted_at_outer_and_never_looked_up() {
    let t = tokens();
    let two = format!("Bearer {}", t.active.reveal());
    for (authorization, key) in [
        (Some("Bearer short"), None),
        (Some("Bearer"), None),
        (None, Some("")),
        (Some(two.as_str()), Some(t.revoked.reveal())),
    ] {
        let fake = Fake::default();
        let outcome = request(&fake, &t, authorization, key);
        assert!(matches!(outcome, Err(Denied::UnknownToken)));
        assert_eq!(fake.calls(), outer_only());
    }
    assert_eq!(t.store.lookups(), 0);
}

#[test]
fn a_flood_of_malformed_tokens_is_refused_at_the_outer_level() {
    let t = tokens();
    let fake = Fake::answering(&[("RATE_LIMIT_OUTER", Count::Over)]);
    let outcome = request(&fake, &t, Some("Bearer short"), None);
    let Err(Denied::Limited(refusal)) = outcome else {
        panic!("refused at the outer level");
    };
    assert_eq!(refusal.level(), "RATE_LIMIT_OUTER");
}

#[test]
fn no_token_is_anonymous_and_a_store_failure_is_a_lookup_error() {
    let mut t = tokens();
    let fake = Fake::default();
    assert!(matches!(
        request(&fake, &t, None, None),
        Ok(Admitted::Anonymous)
    ));
    assert_eq!(fake.calls()[1].0, "RATE_LIMIT_ANONYMOUS");
    t.store.failing = true;
    let outcome = request(&Fake::default(), &t, None, Some(t.active.reveal()));
    assert!(matches!(outcome, Err(Denied::Lookup(StoreError::Database))));
}

/// The marked code of this file between `// README step N: begin` and
/// `// README step N: end`.
fn marked(step: u8) -> String {
    let source = include_str!("main.rs");
    let begin = format!("// README step {step}: begin\n");
    let end = format!("// README step {step}: end\n");
    let start = source.find(&begin).unwrap() + begin.len();
    let stop = source.find(&end).unwrap();
    source[start..stop].to_owned()
}

#[test]
fn the_readme_shows_the_code_of_steps_2_and_4() {
    // The README blocks sit in a numbered list: 3 spaces of indentation.
    let readme: String = include_str!("../../README.md")
        .lines()
        .map(|line| line.strip_prefix("   ").unwrap_or(line))
        .map(|line| format!("{line}\n"))
        .collect();
    for step in [2, 4] {
        let code = format!("```rust\n{}```\n", marked(step));
        assert!(readme.contains(&code), "README step {step} differs");
    }
}
