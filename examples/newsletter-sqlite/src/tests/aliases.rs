//! One inbox is one subscriber: the aliases of an address share one row,
//! one token and one set of send limits.

use super::*;

/// Seven ways to type one Gmail inbox.
const ALIASES: [&str; 7] = [
    "ana@gmail.com",
    "a.na@gmail.com",
    "an.a@gmail.com",
    "ana+1@gmail.com",
    "ana+2@gmail.com",
    "a.n.a+x@gmail.com",
    "ana@googlemail.com",
];

/// `(address, mailbox)` of every row, by id.
async fn addresses(pool: &SqlitePool) -> Vec<(String, String)> {
    sqlx::query_as("SELECT address, mailbox FROM newsletter_subscribers ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_aliases_of_one_inbox_get_one_email_and_share_the_day_limit() {
    let fixture = Fixture::new("aliases").await;
    let pool = &fixture.first;
    let mut sent = 0;
    for alias in ALIASES {
        sent += usize::from(sign_up(pool, alias, None, NOW).await.is_some());
    }
    assert_eq!(sent, 1, "one email for seven aliases at the same second");
    assert_eq!(
        addresses(pool).await,
        [("ana@gmail.com".into(), "ana@gmail.com".into())]
    );
    assert!(
        sign_up(pool, "a.na@gmail.com", None, NOW + 600)
            .await
            .is_some()
    );
    assert!(
        sign_up(pool, "ana+2@googlemail.com", None, NOW + 1_200)
            .await
            .is_some()
    );
    for (step, alias) in (1..).zip(ALIASES) {
        let later = NOW + 1_200 + 600 * step;
        assert_eq!(sign_up(pool, alias, None, later).await, None, "{alias}");
    }
    // A `+tag` of another domain is the same inbox too.
    assert!(sign_up(pool, "bob@example.com", None, NOW).await.is_some());
    assert_eq!(sign_up(pool, "bob+x@example.com", None, NOW).await, None);
}

#[tokio::test]
async fn the_newest_email_decides_the_address_and_the_link() {
    let fixture = Fixture::new("alias-newest").await;
    let pool = &fixture.first;
    let old = sign_up(pool, "ana+old@example.com", None, NOW)
        .await
        .unwrap();
    let new = sign_up(pool, "ana+new@example.com", None, NOW + 600)
        .await
        .unwrap();
    assert_eq!(
        addresses(pool).await,
        [("ana+new@example.com".into(), "ana@example.com".into())]
    );
    assert_eq!(
        confirm_post(pool, &old, NOW + 700).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(
        confirm_post(pool, &new, NOW + 700).await,
        ConfirmDecision::Confirmed
    );
    // A confirmed inbox stays as it is, whichever alias a stranger types.
    let before = snapshot(pool).await;
    assert_eq!(
        sign_up(pool, "ana@example.com", None, NOW + 9_000).await,
        None
    );
    assert_eq!(snapshot(pool).await, before);
}

#[tokio::test]
async fn a_forget_of_any_alias_deletes_the_inbox_in_every_list() {
    let fixture = Fixture::new("alias-forget").await;
    let pool = &fixture.first;
    sign_up(pool, "a.na+x@gmail.com", None, NOW).await.unwrap();
    sign_up_to(pool, "offers", "ana@googlemail.com", None, NOW)
        .await
        .unwrap();
    sign_up(pool, "bob@gmail.com", None, NOW).await.unwrap();
    let forget = sql::forget("ANA@gmail.com").unwrap();
    assert_eq!(execute(pool, &forget.statement()).await.unwrap(), 2);
    assert_eq!(
        addresses(pool).await,
        [("bob@gmail.com".into(), "bob@gmail.com".into())]
    );
}
