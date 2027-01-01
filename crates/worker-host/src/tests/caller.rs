//! The decision with a fake counter and a fake lookup. The real bindings and
//! D1 are in `examples/agent-worker`.
#![allow(clippy::unwrap_used)]

use super::{Caller, Credentials, INVALID_TOKEN, Rules, decide};
use crate::Error;
use agent_surface::Admission;
use api_tokens::sql::{ActiveToken, FoundRow, TouchInterval, find_active};
use api_tokens::{PresentedToken, TokenFormat};
use futures_util::FutureExt;
use rate_limit::{Count, Counter, Key, Level, Levels, OnFailure, Period};
use std::cell::{Cell, RefCell};

const LEVELS: Levels = Levels {
    outer: Level::new("OUTER", 300, Period::Sixty, OnFailure::Refuse),
    anonymous: Level::new("ANONYMOUS", 20, Period::Ten, OnFailure::Refuse),
    token: Level::new("TOKEN", 100, Period::Sixty, OnFailure::Refuse),
};
pub(super) const TOKEN: &str = "app_live_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// Gives `answer` at the level `name`, else "within", and keeps the keys.
struct Fake {
    name: &'static str,
    answer: Count,
    keys: RefCell<Vec<String>>,
}

impl Fake {
    fn new(name: &'static str, answer: Count) -> Self {
        let keys = RefCell::default();
        Self { name, answer, keys }
    }
}

impl Counter for Fake {
    async fn count(&self, level: &Level, key: Key<'_>) -> Count {
        let key = format!("{} {}", level.name(), key.as_str());
        self.keys.borrow_mut().push(key);
        if level.name() == self.name {
            self.answer
        } else {
            Count::Within
        }
    }
}

/// The token with the id 7 for what was presented. Its digest is the
/// presented one (RustCrypto SHA-256 of [`TOKEN`] is checked by `api-tokens`).
pub(super) fn active(presented: &PresentedToken, permissions: &str) -> ActiveToken {
    let find = find_active("app", presented).unwrap();
    let statement = find.statement();
    let digest = match statement.params() {
        [_, api_tokens::sql::Value::Blob(digest)] => digest.to_vec(),
        _ => panic!("?2 is the digest"),
    };
    let row = FoundRow {
        id: 7,
        principal: "ana".to_owned(),
        name: "CI".to_owned(),
        digest,
        last_used_at: None,
        permissions: permissions.to_owned(),
    };
    find.accepted(row).unwrap()
}

/// What the lookup of the test does.
#[derive(Clone, Copy)]
enum Lookup {
    Finds,
    FindsNothing,
    Fails,
}

/// The caller, and the number of lookups.
fn run(counter: &Fake, token: Option<&str>, lookup: Lookup) -> (Result<Caller, Error>, u32) {
    let format = TokenFormat::new("app_live_").unwrap();
    let rules = Rules {
        app: "app",
        format: &format,
        levels: &LEVELS,
        touch: TouchInterval::default(),
    };
    let from = Credentials {
        address: Some("203.0.113.7".to_owned()),
        authorization: token.map(|token| format!("Bearer {token}")),
        x_api_key: None,
    };
    let lookups = Cell::new(0);
    let caller = decide(counter, &rules, &from, async |presented| {
        lookups.set(lookups.get() + 1);
        match lookup {
            Lookup::Finds => Ok(Some(active(&presented, "read"))),
            Lookup::FindsNothing => Ok(None),
            Lookup::Fails => Err(Error::Run),
        }
    });
    (caller.now_or_never().unwrap(), lookups.get())
}

fn within() -> Fake {
    Fake::new("", Count::Within)
}

#[test]
fn no_token_is_anonymous_and_costs_no_lookup() {
    let counter = within();
    let (caller, lookups) = run(&counter, None, Lookup::Fails);
    let caller = caller.unwrap();
    assert_eq!(caller.admission, Admission::Anonymous);
    assert!(caller.token.is_none());
    assert_eq!(lookups, 0);
    let keys = ["OUTER client:203.0.113.7", "ANONYMOUS client:203.0.113.7"];
    assert_eq!(*counter.keys.borrow(), keys);
}

#[test]
fn an_active_token_is_allowed_and_counted_by_its_id() {
    let counter = within();
    let caller = run(&counter, Some(TOKEN), Lookup::Finds).0.unwrap();
    assert_eq!(caller.admission, Admission::Allowed);
    let token = caller.token.unwrap();
    assert!(token.allows("read") && !token.allows("write"));
    assert_eq!(token.principal(), "ana");
    assert_eq!(counter.keys.borrow()[1], "TOKEN token:7");
}

#[test]
fn an_unknown_or_malformed_token_is_never_anonymous() {
    for (token, expected) in [(TOKEN, 1), ("short", 0)] {
        let (caller, lookups) = run(&within(), Some(token), Lookup::FindsNothing);
        let caller = caller.unwrap();
        let challenge = INVALID_TOKEN.to_owned();
        assert_eq!(caller.admission, Admission::Unauthorized { challenge });
        assert!(caller.token.is_none());
        assert_eq!(lookups, expected, "{token}");
    }
}

#[test]
fn a_reached_or_a_failed_limit_refuses() {
    for answer in [Count::Over, Count::Failed] {
        for (level, lookups) in [("OUTER", 0), ("TOKEN", 1)] {
            let counter = Fake::new(level, answer);
            let (caller, ran) = run(&counter, Some(TOKEN), Lookup::Finds);
            let caller = caller.unwrap();
            let retry_after_secs = 60;
            let limited = Admission::RateLimited { retry_after_secs };
            assert_eq!(caller.admission, limited, "{level}");
            assert!(caller.token.is_none(), "{level}");
            assert_eq!(ran, lookups, "{level}");
        }
    }
}

#[test]
fn a_failed_lookup_is_an_error() {
    let caller = run(&within(), Some(TOKEN), Lookup::Fails).0;
    assert!(matches!(caller, Err(Error::Run)));
}
