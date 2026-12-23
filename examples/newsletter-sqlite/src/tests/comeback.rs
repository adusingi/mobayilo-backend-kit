//! After an unsubscribe: a stranger can send at most one confirmation
//! email in 7 days, the row stays unsubscribed until a confirm, the prune
//! keeps it, and an old link of a deleted row says so.

use super::*;

/// Ana subscribes at `NOW`, confirms, and unsubscribes at `NOW + 2`; her
/// id.
async fn ana_unsubscribed(pool: &SqlitePool) -> i64 {
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(id), NOW + 2).await,
        UnsubscribeDecision::Unsubscribed
    );
    id
}

#[tokio::test]
async fn a_stranger_sends_an_unsubscribed_person_one_email_in_7_days() {
    let fixture = Fixture::new("stranger-week").await;
    let pool = &fixture.first;
    ana_unsubscribed(pool).await;
    let mut sent = 0;
    let mut last = 0;
    for day in 0..30 {
        for step in 1..=5 {
            let at = NOW + 2 + day * 86_400 + step * 600;
            if sign_up(pool, "ana@example.com", None, at).await.is_some() {
                sent += 1;
                last = at;
            }
            let state = row(pool, "ana@example.com").await.unwrap().1;
            assert_eq!(state, "unsubscribed", "day {day}");
        }
    }
    assert_eq!(sent, 5, "days 0, 7, 14, 21 and 28");
    let prune = sql::prune(last + 31 * 86_400).unwrap();
    assert_eq!(execute(pool, &prune).await.unwrap(), 0);
    assert_eq!(
        row(pool, "ana@example.com").await.unwrap().1,
        "unsubscribed",
        "the record of the unsubscribe stays"
    );
}

#[tokio::test]
async fn the_week_counts_only_emails_after_the_unsubscribe() {
    let fixture = Fixture::new("week-edge").await;
    let pool = &fixture.first;
    ana_unsubscribed(pool).await;
    let first = NOW + 600;
    assert!(
        sign_up(pool, "ana@example.com", None, first)
            .await
            .is_some()
    );
    let week = sql::UNSUBSCRIBED_BETWEEN_SENDS_SECONDS;
    assert_eq!(
        sign_up(pool, "ana@example.com", None, first + week - 1).await,
        None
    );
    assert!(
        sign_up(pool, "ana@example.com", None, first + week)
            .await
            .is_some()
    );
}

#[tokio::test]
async fn a_person_who_unsubscribed_can_come_back_at_once() {
    let fixture = Fixture::new("come-back").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    let later = NOW + 86_400;
    unsubscribe_post(pool, &unsubscribe_query(id), later).await;
    let again = sign_up(pool, "ana@example.com", None, later + 1)
        .await
        .unwrap();
    assert_eq!(
        confirm_post(pool, &again, later + 2).await,
        ConfirmDecision::Confirmed
    );
    assert_eq!(row(pool, "ana@example.com").await.unwrap().1, "confirmed");
}

#[tokio::test]
async fn an_unsubscribe_clears_the_open_token_of_an_unsubscribed_row() {
    let fixture = Fixture::new("open-token").await;
    let pool = &fixture.first;
    let id = ana_unsubscribed(pool).await;
    let stranger = sign_up(pool, "ana@example.com", None, NOW + 600)
        .await
        .unwrap();
    let query = unsubscribe_query(id);
    assert_eq!(
        unsubscribe_post(pool, &query, NOW + 700).await,
        UnsubscribeDecision::Unsubscribed
    );
    let (digest, at): (Option<Vec<u8>>, i64) =
        sqlx::query_as("SELECT token_digest, unsubscribed_at FROM newsletter_subscribers")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!((digest, at), (None, NOW + 2), "the first time stays");
    assert_eq!(
        confirm_post(pool, &stranger, NOW + 800).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(
        unsubscribe_post(pool, &query, NOW + 900).await,
        UnsubscribeDecision::AlreadyUnsubscribed
    );
}

#[tokio::test]
async fn an_old_link_after_a_forget_says_that_the_subscription_is_gone() {
    let fixture = Fixture::new("older-link").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (old, _, _) = row(pool, "ana@example.com").await.unwrap();
    let forget = sql::forget("ana@example.com").unwrap();
    execute(pool, &forget.statement()).await.unwrap();
    let token = sign_up(pool, "ana@example.com", None, NOW + 2)
        .await
        .unwrap();
    confirm_post(pool, &token, NOW + 3).await;
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(old), NOW + 4).await,
        UnsubscribeDecision::NoSuchSubscription
    );
    assert_eq!(row(pool, "ana@example.com").await.unwrap().1, "confirmed");
}
