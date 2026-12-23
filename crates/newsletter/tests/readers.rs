//! The readers of the confirm page and of the unsubscribe batch, and the
//! limits that the SQL text holds, without a database. The
//! `newsletter-sqlite` example runs them on a real SQLite database.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use newsletter::sql::{
    self, BETWEEN_SENDS_SECONDS, ConfirmPageDecision, ConfirmPolicy,
    UNSUBSCRIBED_BETWEEN_SENDS_SECONDS, UnsubscribeDecision, Value,
};
use newsletter::{ConfirmLink, Error, NewsletterKeys, UnsubscribeLink};

const NOW: i64 = 1_766_000_000;

fn keys() -> NewsletterKeys {
    NewsletterKeys::new(&[7; 32]).unwrap()
}

fn link() -> ConfirmLink {
    ConfirmLink::read(&format!("t={}", "ab".repeat(32))).unwrap()
}

#[test]
fn the_confirm_page_reads_the_row_of_the_link_and_changes_nothing() {
    let keys = keys();
    let link = link();
    let policy = ConfirmPolicy::new(14).unwrap();
    let page = sql::confirm_page(&keys, "news", &link, policy, NOW).unwrap();
    let statement = page.statement();
    assert_eq!(statement.sql(), sql::CONFIRM_PAGE);
    assert!(statement.sql().starts_with("SELECT "));
    let params = statement.params();
    assert_eq!(params.len(), 4);
    assert!(matches!(params[1], Value::Text("news")));
    assert!(matches!(params[2], Value::Integer(NOW)));
    assert!(matches!(params[3], Value::Integer(1_209_600)));
    // The digest is the one of the confirm batch for the same link.
    let consent = newsletter::Consent::new(None, "v1").unwrap();
    let confirm = sql::confirm(&keys, "news", &link, &consent, "POST", policy, NOW).unwrap();
    let (Value::Blob(read), Value::Blob(write)) = (params[0], confirm.statements()[0].params()[0])
    else {
        panic!("digests");
    };
    assert_eq!(read, write);
    assert!(matches!(
        sql::confirm_page(&keys, "News", &link, policy, NOW),
        Err(Error::InvalidList)
    ));
    assert!(matches!(
        sql::confirm_page(&keys, "news", &link, policy, NOW * 1000),
        Err(Error::InvalidTime)
    ));
}

#[test]
fn the_confirm_page_decision_follows_the_row() {
    let keys = keys();
    let link = link();
    let page = sql::confirm_page(&keys, "news", &link, ConfirmPolicy::DEFAULT, NOW).unwrap();
    let decide = |rows: Vec<(i64, Option<String>)>| page.decide(Ok(rows));
    assert!(matches!(
        decide(vec![(0, Some("Ana".into()))]),
        ConfirmPageDecision::Ask { name: Some(name) } if name == "Ana"
    ));
    assert!(matches!(
        decide(vec![(0, None)]),
        ConfirmPageDecision::Ask { name: None }
    ));
    assert!(matches!(
        decide(vec![(1, Some("Ana".into()))]),
        ConfirmPageDecision::AlreadyConfirmed
    ));
    assert!(matches!(
        decide(vec![]),
        ConfirmPageDecision::LinkDoesNotWork
    ));
    for wrong in [
        vec![(0, None), (0, None)],
        vec![(2, None)],
        vec![(-1, None)],
    ] {
        assert!(matches!(decide(wrong), ConfirmPageDecision::Unavailable));
    }
    assert!(matches!(
        page.decide(Err(())),
        ConfirmPageDecision::Unavailable
    ));
}

#[test]
fn the_unsubscribe_reader_needs_both_results_in_order() {
    let keys = keys();
    let url = keys
        .unsubscribe_url("news", 3, "https://example.com/u")
        .unwrap();
    let link = UnsubscribeLink::read(&keys, "news", url.split_once('?').unwrap().1).unwrap();
    let batch = sql::unsubscribe(&link, "POST", NOW).unwrap();
    let [update, find] = batch.statements();
    assert_eq!(
        (update.sql(), find.sql()),
        (sql::UNSUBSCRIBE, sql::FIND_UNSUBSCRIBED)
    );
    let decide = |rows: &[usize]| batch.decide(Ok(rows));
    assert_eq!(decide(&[1, 1]), UnsubscribeDecision::Unsubscribed);
    assert_eq!(decide(&[0, 1]), UnsubscribeDecision::AlreadyUnsubscribed);
    assert_eq!(decide(&[0, 0]), UnsubscribeDecision::NoSuchSubscription);
    for wrong in [&[1, 0][..], &[1][..], &[][..], &[2, 1][..], &[1, 1, 1][..]] {
        assert_eq!(decide(wrong), UnsubscribeDecision::Unavailable, "{wrong:?}");
    }
    assert_eq!(batch.decide(Err(())), UnsubscribeDecision::Unavailable);
}

#[test]
fn the_limits_in_the_sql_are_the_documented_constants() {
    assert_eq!(BETWEEN_SENDS_SECONDS, 600);
    assert_eq!(UNSUBSCRIBED_BETWEEN_SENDS_SECONDS, 7 * 86_400);
    let subscribe = sql::SUBSCRIBE;
    assert!(subscribe.contains(&format!("excluded.sent_at_1 - {BETWEEN_SENDS_SECONDS}")));
    assert!(subscribe.contains("excluded.sent_at_1 - 86400"));
    assert!(subscribe.contains(&format!(
        "excluded.sent_at_1 - {UNSUBSCRIBED_BETWEEN_SENDS_SECONDS}"
    )));
    // The update never sets the state: an unsubscribed row stays so.
    let set = subscribe.split_once("DO UPDATE SET").unwrap().1;
    let set = set.split_once(" WHERE ").unwrap().0;
    assert!(!set.contains("state"), "{set}");
}
