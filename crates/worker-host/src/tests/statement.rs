#![allow(clippy::unwrap_used)]

use super::{MAX_INTEGER, Param, Statement, number};
use crate::Error;

/// A statement as text, to compare it.
fn shown(statement: &impl Statement) -> (&'static str, Vec<String>) {
    let params = statement.params().into_iter().map(|param| match param {
        Param::Null => "null".to_owned(),
        Param::Integer(n) => n.to_string(),
        Param::Text(text) => format!("'{text}'"),
        Param::Blob(bytes) => format!("{} bytes from {}", bytes.len(), bytes[0]),
    });
    (statement.sql(), params.collect())
}

#[test]
fn an_integer_is_exact_or_refused() {
    for n in [0, -1, 1_800_000_000, MAX_INTEGER, -MAX_INTEGER] {
        assert_eq!(number(n).unwrap() as i64, n);
    }
    for n in [MAX_INTEGER + 1, -MAX_INTEGER - 1, i64::MAX, i64::MIN] {
        assert_eq!(number(n), Err(Error::Integer), "{n}");
    }
}

#[test]
fn agent_activity() {
    use agent_activity::{Action, Effect, sql};
    let action = Action {
        app: "app",
        principal: "ana",
        at: 1_800_000_000,
        token_id: 7,
        token_name: "CI",
        tool: "save",
        interface: "mcp",
        outcome: "ok",
        effect: Effect::Change,
        target: None,
    };
    let (text, params) = shown(&sql::insert(&action).unwrap());
    assert_eq!(text, sql::INSERT_ACTIVITY);
    assert_eq!(params[..4], ["'app'", "'ana'", "1800000000", "7"]);
    assert_eq!(params[8..], ["'change'", "null"]);
}

#[test]
fn a_reference_is_the_same_statement() {
    let statement = agent_activity::sql::list("app", "ana", Some(9), 20).unwrap();
    let through: &dyn Statement = &statement;
    assert_eq!(shown(&through), shown(&statement));
}

#[test]
fn api_tokens() {
    use api_tokens::{TokenFormat, sql};
    let format = TokenFormat::new("app_live_").unwrap();
    let token = format!("Bearer app_live_{}", "A".repeat(32));
    let presented = format.from_headers(Some(&token), None).unwrap().unwrap();
    let find = sql::find_active("app", &presented).unwrap();
    let (text, params) = shown(&find.statement());
    assert_eq!(text, sql::FIND_ACTIVE_TOKEN);
    assert_eq!(params[0], "'app'");
    assert!(params[1].starts_with("32 bytes"));
    let revoke = sql::revoke("app", "ana", 7, 1_800_000_000).unwrap();
    assert!(shown(&revoke).1.contains(&"7".to_owned()));
}

#[test]
fn passwordless_auth() {
    use passwordless_auth::sql;
    let (text, params) = shown(&sql::retire_session("app", &[9; 32]));
    assert_eq!(text, sql::RETIRE_SESSION);
    assert!(params.contains(&"'app'".to_owned()));
    assert!(params.contains(&"32 bytes from 9".to_owned()));
}

#[test]
fn forms() {
    use forms::sql;
    let (text, params) = shown(&sql::prune(1_800_000_000).unwrap());
    assert_eq!(text, sql::PRUNE_SENDS);
    assert!(params.iter().all(|param| param.parse::<i64>().is_ok()));
}

#[test]
fn newsletter() {
    use newsletter::{NewsletterKeys, Subscription, sql};
    let keys = NewsletterKeys::new(&[7; 32]).unwrap();
    let person = Subscription::new("news", "ana@example.com", None, "page").unwrap();
    let subscribe = sql::subscribe(&keys, &person, 1_800_000_000).unwrap();
    let (text, params) = shown(&subscribe.statement());
    assert_eq!(text, sql::SUBSCRIBE);
    for expected in ["null", "'news'", "1800000000"] {
        assert!(params.contains(&expected.to_owned()), "{expected}");
    }
    assert!(params.iter().any(|param| param.starts_with("32 bytes")));
}

#[test]
fn payments() {
    use stripe_protocol::sql::{Statement as Payment, Value};
    let values = vec![Value::Null, Value::Integer(5), Value::from("usd")];
    let (text, params) = shown(&Payment::new("SELECT ?1, ?2, ?3", values));
    assert_eq!(text, "SELECT ?1, ?2, ?3");
    assert_eq!(params, ["null", "5", "'usd'"]);
}
