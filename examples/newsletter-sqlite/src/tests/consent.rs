//! The person who has the inbox decides the name and the consent: the
//! confirm page shows the name of the row, and its `POST` writes the name
//! and the consent version.

use super::*;

/// `(name, consent, source)` of the only row.
async fn record(pool: &SqlitePool) -> (Option<String>, Option<String>, String) {
    sqlx::query_as("SELECT name, consent, source FROM newsletter_subscribers")
        .fetch_one(pool)
        .await
        .unwrap()
}

const STRANGER: &str = "Your account is locked, call +1 555 0100";

#[tokio::test]
async fn a_stranger_decides_neither_the_name_nor_the_consent() {
    let fixture = Fixture::new("stranger-name").await;
    let pool = &fixture.first;
    let first = sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    let second = sign_up(pool, "ana@example.com", Some(STRANGER), NOW + 600)
        .await
        .unwrap();
    assert!(matches!(
        confirm_get(pool, &first, NOW + 700).await,
        ConfirmPageDecision::LinkDoesNotWork
    ));
    // The page shows the name of the row in a field that Ana can change.
    assert!(matches!(
        confirm_get(pool, &second, NOW + 700).await,
        ConfirmPageDecision::Ask { name: Some(name) } if name == STRANGER
    ));
    assert_eq!(
        record(pool).await,
        (Some(STRANGER.into()), None, "footer".into()),
        "no consent before the confirm"
    );
    let consent = Consent::new(Some("Ana"), "2026-12-v2").unwrap();
    assert_eq!(
        confirm_as(pool, &second, &consent, NOW + 800).await,
        ConfirmDecision::Confirmed
    );
    assert_eq!(
        record(pool).await,
        (
            Some("Ana".into()),
            Some("2026-12-v2".into()),
            "footer".into()
        )
    );
}

#[tokio::test]
async fn an_empty_name_field_is_no_name_and_a_second_post_changes_nothing() {
    let fixture = Fixture::new("empty-name").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    let cleared = Consent::new(Some("  "), "v1").unwrap();
    assert_eq!(
        confirm_as(pool, &token, &cleared, NOW + 1).await,
        ConfirmDecision::Confirmed
    );
    assert_eq!(record(pool).await.0, None);
    let (before, writes) = (snapshot(pool).await, changes(pool).await);
    let other = Consent::new(Some("Mallory"), "v9").unwrap();
    assert_eq!(
        confirm_as(pool, &token, &other, NOW + 2).await,
        ConfirmDecision::AlreadyConfirmed
    );
    assert_eq!(
        (snapshot(pool).await, changes(pool).await),
        (before, writes)
    );
}

#[tokio::test]
async fn the_confirm_page_tells_each_case_at_once_and_writes_nothing() {
    let fixture = Fixture::new("page-get").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    let (before, writes) = (snapshot(pool).await, changes(pool).await);
    assert!(matches!(
        confirm_get(pool, &token, NOW + 7 * 86_400 - 1).await,
        ConfirmPageDecision::Ask { name: Some(name) } if name == "Ana"
    ));
    assert!(matches!(
        confirm_get(pool, &token, NOW + 7 * 86_400).await,
        ConfirmPageDecision::LinkDoesNotWork
    ));
    assert!(matches!(
        confirm_get(pool, &"cd".repeat(32), NOW + 1).await,
        ConfirmPageDecision::LinkDoesNotWork
    ));
    assert_eq!(
        (snapshot(pool).await, changes(pool).await),
        (before, writes)
    );
    confirm_post(pool, &token, NOW + 2).await;
    for later in [NOW + 3, NOW + 40 * 86_400] {
        assert!(matches!(
            confirm_get(pool, &token, later).await,
            ConfirmPageDecision::AlreadyConfirmed
        ));
    }
    // After an unsubscribe, the old link does not work on the page either.
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    unsubscribe_post(pool, &unsubscribe_query(id), NOW + 4).await;
    assert!(matches!(
        confirm_get(pool, &token, NOW + 5).await,
        ConfirmPageDecision::LinkDoesNotWork
    ));
}
