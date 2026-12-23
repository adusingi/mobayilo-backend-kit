//! At most one confirmation email in 10 minutes and 3 in 24 hours for one
//! address of a list. A refused repeat writes nothing and keeps the link.

use super::*;

#[tokio::test]
async fn one_email_in_ten_minutes_and_the_earlier_link_stays_valid() {
    let fixture = Fixture::new("ten-minutes").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    let (before, writes) = (snapshot(pool).await, changes(pool).await);
    for later in [NOW, NOW + 1, NOW + 599] {
        assert_eq!(
            sign_up(pool, "ana@example.com", Some("Other"), later).await,
            None
        );
    }
    assert_eq!(snapshot(pool).await, before, "the name and the token stay");
    assert_eq!(changes(pool).await, writes, "no write at all");
    assert_eq!(
        confirm_post(pool, &token, NOW + 599).await,
        ConfirmDecision::Confirmed
    );
}

#[tokio::test]
async fn three_emails_in_24_hours() {
    let fixture = Fixture::new("three").await;
    let pool = &fixture.first;
    let address = "ana@example.com";
    assert!(sign_up(pool, address, None, NOW).await.is_some());
    assert!(sign_up(pool, address, None, NOW + 600).await.is_some());
    assert!(sign_up(pool, address, None, NOW + 1_200).await.is_some());
    let writes = changes(pool).await;
    assert_eq!(sign_up(pool, address, None, NOW + 1_800).await, None);
    assert_eq!(sign_up(pool, address, None, NOW + 86_399).await, None);
    assert_eq!(changes(pool).await, writes);
    // 24 hours after the first, one more; then again after the second.
    assert!(sign_up(pool, address, None, NOW + 86_400).await.is_some());
    assert_eq!(sign_up(pool, address, None, NOW + 86_400 + 599).await, None);
    assert_eq!(sign_up(pool, address, None, NOW + 86_999).await, None);
    assert!(sign_up(pool, address, None, NOW + 87_000).await.is_some());
}

#[tokio::test]
async fn the_limits_of_one_address_do_not_touch_another() {
    let fixture = Fixture::new("other-address").await;
    let pool = &fixture.first;
    assert!(sign_up(pool, "ana@example.com", None, NOW).await.is_some());
    assert!(sign_up(pool, "bob@example.com", None, NOW).await.is_some());
    assert!(
        sign_up_to(pool, "offers", "ana@example.com", None, NOW)
            .await
            .is_some()
    );
}

#[tokio::test]
async fn an_unsubscribe_keeps_the_send_history() {
    let fixture = Fixture::new("history").await;
    let pool = &fixture.first;
    let address = "ana@example.com";
    for at in [NOW, NOW + 600, NOW + 1_200] {
        assert!(sign_up(pool, address, None, at).await.is_some());
    }
    let (id, _, _) = row(pool, address).await.unwrap();
    unsubscribe_post(pool, &unsubscribe_query(id), NOW + 1_300).await;
    assert_eq!(sign_up(pool, address, None, NOW + 1_900).await, None);
}

#[tokio::test]
async fn a_new_email_writes_the_new_address_name_and_source_of_the_link() {
    let fixture = Fixture::new("labels").await;
    let pool = &fixture.first;
    sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    let request = Subscription::new(LIST, "ana+blog@example.com", None, "blog").unwrap();
    let decision = subscribe(pool, sql::subscribe(&KEYS, &request, NOW + 600).unwrap()).await;
    assert!(matches!(decision, SubscribeDecision::SendConfirmation(_)));
    type Found = (
        String,
        Option<String>,
        Option<String>,
        String,
        i64,
        i64,
        Option<i64>,
        i64,
    );
    let found: Found = sqlx::query_as(
        "SELECT address, name, consent, source, token_at, sent_at_1, sent_at_2, created_at \
         FROM newsletter_subscribers",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        found,
        (
            "ana+blog@example.com".into(),
            None,
            None,
            "blog".into(),
            NOW + 600,
            NOW + 600,
            Some(NOW),
            NOW
        )
    );
}
