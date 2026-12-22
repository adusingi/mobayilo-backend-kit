//! The builders of the storage contract: the order of the parameters, the
//! digests, the times, and the decision.

mod support;

use forms::sql::{
    DailyLimits, FIND_STAMP, PRUNE_KEEP_SECONDS, PRUNE_SENDS, RECORD_SEND, Record, SCHEMA,
    SendDecision, Value, prune, record,
};
use forms::{Accepted, MAX_AGE_LIMIT_SECONDS};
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
    let [statement, find] = made.statements() else {
        panic!("one batch of two statements");
    };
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
    // The second statement asks for the same stamp, and only for it.
    assert_eq!(find.sql(), FIND_STAMP);
    assert_eq!(find.params().len(), 1);
    assert_eq!(blob(&find.params()[0]), stamp);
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
    assert_eq!(blob(&again.statements()[0].params()[1]), stamp);
    let other = record(
        &keys,
        &accepted(NOW - 10),
        "client:x",
        "network:y",
        DailyLimits::DEFAULT,
        NOW,
    );
    let other = other.unwrap_or_else(|e| panic!("{e}"));
    assert_ne!(blob(&other.statements()[0].params()[1]), stamp);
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
    assert_ne!(blob(&foreign.statements()[0].params()[2]), client);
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
fn the_prune_keeps_every_row_whose_stamp_can_come_back_under_any_policy() {
    // The longest policy that a host can set is 7 days: a row younger than
    // this can stop the replay of a stamp, whatever the policy of the host.
    assert_eq!(PRUNE_KEEP_SECONDS, MAX_AGE_LIMIT_SECONDS as i64);
    let pruned = prune(NOW).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pruned.sql(), PRUNE_SENDS);
    assert_eq!(integer(&pruned.params()[0]), NOW - 7 * 86_400);
    assert!(prune(-1).is_err());
}

fn made() -> Record {
    let made = record(
        &keys(),
        &accepted(NOW - 10),
        "c",
        "n",
        DailyLimits::DEFAULT,
        NOW,
    );
    made.unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_rows_of_the_batch_decide_and_the_rest_fails_closed() {
    let made = made();
    // [rows of the insert, rows of the stamp query]
    assert_eq!(made.decide(Ok(&[1, 1])), SendDecision::Send);
    assert_eq!(made.decide(Ok(&[0, 1])), SendDecision::AlreadySent);
    assert_eq!(made.decide(Ok(&[0, 0])), SendDecision::LimitReached);
    // A wrong order, a wrong count, or an error: never a send.
    for rows in [
        &[1, 0][..],
        &[1],
        &[],
        &[0],
        &[1, 1, 1],
        &[2, 1],
        &[1, 2],
        &[0, 2],
    ] {
        assert_eq!(made.decide(Ok(rows)), SendDecision::Unavailable, "{rows:?}");
    }
    assert_eq!(made.decide(Err(())), SendDecision::Unavailable);
}

#[test]
fn the_table_stores_no_text_but_the_form_name() {
    let table = &SCHEMA[SCHEMA.find("CREATE TABLE").unwrap_or(0)..SCHEMA.find(");").unwrap_or(0)];
    assert_eq!(table.matches(" TEXT ").count(), 1, "only the form name");
    assert!(table.contains("form TEXT NOT NULL"));
    assert!(!table.contains("replays"), "a replay writes nothing");
    for statement in [RECORD_SEND, FIND_STAMP, PRUNE_SENDS] {
        let mut used: Vec<u32> = (1..=8)
            .filter(|n| statement.contains(&format!("?{n}")))
            .collect();
        used.dedup();
        let count = if statement == RECORD_SEND { 8 } else { 1 };
        assert_eq!(used, (1..=count).collect::<Vec<_>>());
    }
}

#[test]
fn the_insert_asks_for_the_stamp_before_it_counts() {
    // SQLite stops an AND at its first false term: a known stamp runs no
    // count (the SQLite example measures it).
    let known =
        RECORD_SEND.find("WHERE NOT EXISTS (SELECT 1 FROM form_sends WHERE stamp_digest = ?2)");
    let first_count = RECORD_SEND.find("count(*)");
    assert!(matches!((known, first_count), (Some(a), Some(b)) if a < b));
    assert!(RECORD_SEND.contains("ON CONFLICT (stamp_digest) DO NOTHING"));
    assert!(RECORD_SEND.ends_with("RETURNING sent_at"));
}
