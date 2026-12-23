//! The statements and their readers, without a database. The
//! `newsletter-sqlite` example runs them on a real SQLite database.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use newsletter::sql::{
    self, ConfirmDecision, ConfirmPolicy, MAX_ID, MAX_PAGE_ROWS, PRUNE_KEEP_SECONDS,
    SubscribeDecision, Value,
};
use newsletter::{ConfirmLink, Consent, Error, NewsletterKeys, Subscription, UnsubscribeLink};

const NOW: i64 = 1_766_000_000;

fn keys() -> NewsletterKeys {
    NewsletterKeys::new(&[7; 32]).unwrap()
}

fn subscription(name: Option<&str>) -> Subscription {
    Subscription::new("news", "Ana+News@Example.com", name, "footer").unwrap()
}

fn consent() -> Consent {
    Consent::new(Some("Ana"), "2026-12-v1").unwrap()
}

/// The highest `?n` in `sql`.
fn highest_parameter(sql: &str) -> usize {
    sql.split('?')
        .skip(1)
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .max()
        .unwrap_or(0)
}

fn texts(params: &[Value<'_>]) -> Vec<String> {
    params
        .iter()
        .map(|value| match value {
            Value::Null => "NULL".to_owned(),
            Value::Integer(n) => n.to_string(),
            Value::Text(t) => (*t).to_owned(),
            Value::Blob(b) => format!("blob{}", b.len()),
        })
        .collect()
}

#[test]
fn subscribe_binds_every_parameter_in_order() {
    let keys = keys();
    let sub = subscription(Some("Ana"));
    let subscribe = sql::subscribe(&keys, &sub, NOW).unwrap();
    let statement = subscribe.statement();
    assert_eq!(statement.sql(), sql::SUBSCRIBE);
    assert_eq!(highest_parameter(statement.sql()), statement.params().len());
    assert_eq!(
        texts(statement.params()),
        [
            "news",
            "ana+news@example.com",
            "ana@example.com",
            "Ana",
            "footer",
            "blob32",
            "1766000000"
        ]
    );
    let none = subscription(None);
    let subscribe = sql::subscribe(&keys, &none, NOW).unwrap();
    assert_eq!(texts(subscribe.statement().params())[3], "NULL");
}

#[test]
fn two_subscribes_get_two_different_tokens() {
    let keys = keys();
    let sub = subscription(None);
    let digest = |s: &sql::Subscribe<'_>| match s.statement().params()[5] {
        Value::Blob(bytes) => *bytes,
        _ => panic!("a digest"),
    };
    let first = sql::subscribe(&keys, &sub, NOW).unwrap();
    let second = sql::subscribe(&keys, &sub, NOW).unwrap();
    assert_ne!(digest(&first), digest(&second));
}

#[test]
fn only_one_stored_row_gives_the_token() {
    let keys = keys();
    let sub = subscription(None);
    let decide = |rows| sql::subscribe(&keys, &sub, NOW).unwrap().decide(rows);
    assert!(matches!(
        decide(Ok(1)),
        SubscribeDecision::SendConfirmation(_)
    ));
    assert!(matches!(decide(Ok(0)), SubscribeDecision::NothingToSend));
    assert!(matches!(decide(Ok(2)), SubscribeDecision::Unavailable));
    assert!(matches!(decide(Err(())), SubscribeDecision::Unavailable));
}

#[test]
fn the_token_of_the_email_is_the_one_whose_digest_is_stored() {
    let consent = consent();
    let keys = keys();
    let sub = subscription(None);
    let subscribe = sql::subscribe(&keys, &sub, NOW).unwrap();
    let Value::Blob(stored) = subscribe.statement().params()[5] else {
        panic!("a digest");
    };
    let stored = *stored;
    let SubscribeDecision::SendConfirmation(token) = subscribe.decide(Ok(1)) else {
        panic!("send");
    };
    let link = ConfirmLink::read(&format!("t={}", token.as_hex())).unwrap();
    let confirm = sql::confirm(
        &keys,
        "news",
        &link,
        &consent,
        "POST",
        ConfirmPolicy::DEFAULT,
        NOW,
    )
    .unwrap();
    let [update, find] = confirm.statements();
    assert!(matches!(update.params()[0], Value::Blob(d) if *d == stored));
    assert!(matches!(find.params()[0], Value::Blob(d) if *d == stored));
    // The same token for another list has another digest.
    let other = sql::confirm(
        &keys,
        "offers",
        &link,
        &consent,
        "POST",
        ConfirmPolicy::DEFAULT,
        NOW,
    )
    .unwrap();
    assert!(matches!(other.statements()[0].params()[0], Value::Blob(d) if *d != stored));
}

#[test]
fn a_clock_in_milliseconds_is_refused_everywhere() {
    let consent = consent();
    let keys = keys();
    let sub = subscription(None);
    let ms = NOW * 1000;
    assert!(matches!(
        sql::subscribe(&keys, &sub, ms),
        Err(Error::InvalidTime)
    ));
    assert!(matches!(
        sql::subscribe(&keys, &sub, -1),
        Err(Error::InvalidTime)
    ));
    let link = ConfirmLink::read(&format!("t={}", "ab".repeat(32))).unwrap();
    let policy = ConfirmPolicy::DEFAULT;
    assert!(matches!(
        sql::confirm(&keys, "news", &link, &consent, "POST", policy, ms),
        Err(Error::InvalidTime)
    ));
    let url = keys
        .unsubscribe_url("news", 3, "https://example.com/u")
        .unwrap();
    let unsubscribe = UnsubscribeLink::read(&keys, "news", url.split_once('?').unwrap().1).unwrap();
    assert!(matches!(
        sql::unsubscribe(&unsubscribe, "POST", ms),
        Err(Error::InvalidTime)
    ));
    assert!(matches!(sql::prune(ms), Err(Error::InvalidTime)));
}

#[test]
fn a_get_gets_no_statement_that_changes_a_row() {
    let consent = consent();
    let keys = keys();
    let link = ConfirmLink::read(&format!("t={}", "ab".repeat(32))).unwrap();
    let policy = ConfirmPolicy::DEFAULT;
    for method in ["GET", "HEAD", "post", "PUT", ""] {
        assert!(matches!(
            sql::confirm(&keys, "news", &link, &consent, method, policy, NOW),
            Err(Error::NotPost)
        ));
    }
    let url = keys
        .unsubscribe_url("news", 3, "https://example.com/u")
        .unwrap();
    let unsubscribe = UnsubscribeLink::read(&keys, "news", url.split_once('?').unwrap().1).unwrap();
    for method in ["GET", "HEAD", "post"] {
        assert!(matches!(
            sql::unsubscribe(&unsubscribe, method, NOW),
            Err(Error::NotPost)
        ));
    }
    let batch = sql::unsubscribe(&unsubscribe, "POST", NOW).unwrap();
    let [update, find] = batch.statements();
    assert_eq!(texts(update.params()), ["3", "news", "1766000000"]);
    assert_eq!(highest_parameter(update.sql()), 3);
    assert_eq!(texts(find.params()), ["3", "news"]);
    assert_eq!(highest_parameter(find.sql()), 2);
}

#[test]
fn the_confirm_reader_needs_both_results_in_order() {
    let consent = consent();
    let keys = keys();
    let link = ConfirmLink::read(&format!("t={}", "ab".repeat(32))).unwrap();
    let confirm = sql::confirm(
        &keys,
        "news",
        &link,
        &consent,
        "POST",
        ConfirmPolicy::DEFAULT,
        NOW,
    )
    .unwrap();
    let decide = |rows: &[usize]| confirm.decide(Ok(rows));
    assert_eq!(decide(&[1, 1]), ConfirmDecision::Confirmed);
    assert_eq!(decide(&[0, 1]), ConfirmDecision::AlreadyConfirmed);
    assert_eq!(decide(&[0, 0]), ConfirmDecision::LinkDoesNotWork);
    for wrong in [
        &[1, 0][..],
        &[1][..],
        &[0][..],
        &[][..],
        &[1, 1, 1][..],
        &[2, 1][..],
    ] {
        assert_eq!(decide(wrong), ConfirmDecision::Unavailable, "{wrong:?}");
    }
    assert_eq!(confirm.decide(Err(())), ConfirmDecision::Unavailable);
    let [update, find] = confirm.statements();
    assert_eq!(highest_parameter(update.sql()), update.params().len());
    assert_eq!(highest_parameter(find.sql()), find.params().len());
    assert_eq!(
        texts(update.params())[1..],
        ["news", "1766000000", "604800", "Ana", "2026-12-v1"]
    );
    let nameless = Consent::new(Some(" "), "v2").unwrap();
    let confirm = sql::confirm(
        &keys,
        "news",
        &link,
        &nameless,
        "POST",
        ConfirmPolicy::DEFAULT,
        NOW,
    )
    .unwrap();
    assert_eq!(texts(confirm.statements()[0].params())[4..], ["NULL", "v2"]);
}

#[test]
fn the_care_statements_are_bounded() {
    let page = sql::confirmed_page("news", 0, MAX_PAGE_ROWS).unwrap();
    assert_eq!(texts(page.params()), ["news", "0", "1000"]);
    assert!(sql::confirmed_page("news", MAX_ID, 1).is_ok());
    for (after, limit) in [(-1, 10), (MAX_ID + 1, 10), (0, 0), (0, MAX_PAGE_ROWS + 1)] {
        assert!(matches!(
            sql::confirmed_page("news", after, limit),
            Err(Error::InvalidPolicy)
        ));
    }
    assert!(matches!(
        sql::confirmed_page("News", 0, 10),
        Err(Error::InvalidList)
    ));
    assert_eq!(
        texts(sql::count_by_state("news").unwrap().params()),
        ["news"]
    );
    let forget = sql::forget(" A.na+Old@GoogleMail.com").unwrap();
    assert_eq!(texts(forget.statement().params()), ["ana@gmail.com"]);
    assert!(matches!(sql::forget("nobody"), Err(Error::InvalidAddress)));
}

#[test]
fn the_prune_never_deletes_a_link_that_still_works() {
    let longest = i64::from(sql::MAX_VALID_DAYS) * 86_400;
    assert!(PRUNE_KEEP_SECONDS >= longest);
    assert_eq!(PRUNE_KEEP_SECONDS, 30 * 86_400);
    let prune = sql::prune(NOW).unwrap();
    assert_eq!(texts(prune.params()), [(NOW - 30 * 86_400).to_string()]);
}
