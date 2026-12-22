//! The builders of the storage contract: the order of the parameters, the
//! digests, the times, and the decision.

mod support;

use forms::sql::{
    DailyLimits, PRUNE_SENDS, RECORD_SEND, SCHEMA, SendDecision, Value, decide, prune, record,
};
use forms::{Accepted, StampPolicy};
use support::*;

fn accepted(at: i64) -> Accepted {
    receive(&post(at, |_| {}), NOW).unwrap_or_else(|r| panic!("{r:?}"))
}

fn blob(value: &Value) -> [u8; 32] {
    match value {
        Value::Blob(bytes) => *bytes,
        _ => panic!("not a blob"),
    }
}

fn integer(value: &Value) -> i64 {
    match value {
        Value::Integer(n) => *n,
        _ => panic!("not an integer"),
    }
}

#[test]
fn the_record_binds_the_form_the_digests_the_time_and_the_limits_in_order() {
    let keys = keys();
    let sent = accepted(NOW - 10);
    let made = record(
        &keys,
        &sent,
        "client:203.0.113.7",
        "network:203.0.113.7",
        DailyLimits::DEFAULT,
        NOW,
    );
    let made = made.unwrap_or_else(|e| panic!("{e}"));
    let statement = made.statement();
    assert_eq!(statement.sql(), RECORD_SEND);
    let params = statement.params();
    assert_eq!(params.len(), 8);
    assert!(matches!(params[0], Value::Text("contact")));
    let (stamp, client, network) = (blob(&params[1]), blob(&params[2]), blob(&params[3]));
    assert!(
        stamp != client && client != network && stamp != network,
        "kinds are separate"
    );
    let ints: Vec<i64> = params[4..].iter().map(integer).collect();
    assert_eq!(ints, [NOW, 10, 30, 200]);
    // The same stamp gives the same digest; another stamp another one.
    let again = record(
        &keys,
        &sent,
        "client:x",
        "network:y",
        DailyLimits::DEFAULT,
        NOW + 5,
    );
    let again = again.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(blob(&again.statement().params()[1]), stamp);
    let other = record(
        &keys,
        &accepted(NOW - 10),
        "client:x",
        "network:y",
        DailyLimits::DEFAULT,
        NOW,
    );
    let other = other.unwrap_or_else(|e| panic!("{e}"));
    assert_ne!(blob(&other.statement().params()[1]), stamp);
    // Another master key gives other digests: the table cannot be joined.
    let other_keys = forms::FormKeys::new(&[9; 32]).unwrap_or_else(|e| panic!("{e}"));
    let foreign = record(
        &other_keys,
        &sent,
        "client:203.0.113.7",
        "n",
        DailyLimits::DEFAULT,
        NOW,
    );
    let foreign = foreign.unwrap_or_else(|e| panic!("{e}"));
    assert_ne!(blob(&foreign.statement().params()[2]), client);
    assert!(record(&keys, &sent, "c", "n", DailyLimits::DEFAULT, NOW * 1000).is_err());
}

#[test]
fn limits_are_checked() {
    assert!(DailyLimits::new(1, 1, 1).is_ok());
    assert!(DailyLimits::new(0, 30, 200).is_err());
    assert!(DailyLimits::new(10, 30, 1_000_001).is_err());
    assert_eq!(DailyLimits::default(), DailyLimits::DEFAULT);
}

#[test]
fn the_prune_keeps_every_row_whose_stamp_can_come_back() {
    let day = prune(NOW, StampPolicy::DEFAULT).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(day.sql(), PRUNE_SENDS);
    assert_eq!(integer(&day.params()[0]), NOW - 86_400);
    let week = StampPolicy::new(3, 7 * 86_400).unwrap_or_else(|e| panic!("{e}"));
    let long = prune(NOW, week).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(integer(&long.params()[0]), NOW - 7 * 86_400);
    let short = StampPolicy::new(3, 600).unwrap_or_else(|e| panic!("{e}"));
    let short = prune(NOW, short).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        integer(&short.params()[0]),
        NOW - 86_400,
        "the day still counts"
    );
    assert!(prune(-1, StampPolicy::DEFAULT).is_err());
}

#[test]
fn one_new_row_sends_a_replay_is_told_apart_and_the_rest_fails_closed() {
    assert_eq!(decide(Ok(&[0])), SendDecision::Send);
    assert_eq!(decide(Ok(&[1])), SendDecision::AlreadySent);
    assert_eq!(decide(Ok(&[7])), SendDecision::AlreadySent);
    assert_eq!(decide(Ok(&[])), SendDecision::LimitReached);
    assert_eq!(decide(Ok(&[0, 0])), SendDecision::Unavailable);
    assert_eq!(decide(Ok(&[-1])), SendDecision::Unavailable);
    assert_eq!(decide(Err(())), SendDecision::Unavailable);
}

#[test]
fn the_table_stores_no_text_but_the_form_name() {
    let table = &SCHEMA[SCHEMA.find("CREATE TABLE").unwrap_or(0)..SCHEMA.find(");").unwrap_or(0)];
    assert_eq!(table.matches(" TEXT ").count(), 1, "only the form name");
    assert!(table.contains("form TEXT NOT NULL"));
    for statement in [RECORD_SEND, PRUNE_SENDS] {
        let mut used: Vec<u32> = (1..=8)
            .filter(|n| statement.contains(&format!("?{n}")))
            .collect();
        used.dedup();
        let count = if statement == RECORD_SEND { 8 } else { 1 };
        assert_eq!(used, (1..=count).collect::<Vec<_>>());
    }
}
