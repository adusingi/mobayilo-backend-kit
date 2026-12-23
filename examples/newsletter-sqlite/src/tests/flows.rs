//! The path of one person: subscribe, confirm, unsubscribe, subscribe
//! again, and the old links on the way.

use super::*;

#[tokio::test]
async fn subscribe_confirm_and_a_second_use_of_the_link() {
    let fixture = Fixture::new("flow").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "Ana@Example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    let (_, state, name) = row(pool, "ana@example.com").await.unwrap();
    assert_eq!((state.as_str(), name.as_deref()), ("pending", Some("Ana")));
    assert_eq!(
        confirm_post(pool, &token, NOW + 60).await,
        ConfirmDecision::Confirmed
    );
    let before = snapshot(pool).await;
    // The second use says "already confirmed", also after the validity.
    assert_eq!(
        confirm_post(pool, &token, NOW + 120).await,
        ConfirmDecision::AlreadyConfirmed
    );
    assert_eq!(
        confirm_post(pool, &token, NOW + 40 * 86_400).await,
        ConfirmDecision::AlreadyConfirmed
    );
    assert_eq!(snapshot(pool).await, before, "a repeat writes nothing");
    let (confirmed_at, consent, source): (i64, String, String) =
        sqlx::query_as("SELECT confirmed_at, consent, source FROM newsletter_subscribers")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(
        (confirmed_at, consent.as_str(), source.as_str()),
        (NOW + 60, "2026-12-v1", "footer")
    );
}

#[tokio::test]
async fn a_confirmed_address_changes_nothing_also_not_the_name() {
    let fixture = Fixture::new("confirmed").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (before, writes) = (snapshot(pool).await, changes(pool).await);
    for later in [NOW + 2, NOW + 3_600, NOW + 90_000, NOW + 400 * 86_400] {
        assert_eq!(
            sign_up(pool, "ana@example.com", Some("Mallory"), later).await,
            None
        );
    }
    assert_eq!(snapshot(pool).await, before);
    assert_eq!(changes(pool).await, writes, "no write at all");
}

#[tokio::test]
async fn an_old_token_stops_working_when_a_new_one_is_sent() {
    let fixture = Fixture::new("old-token").await;
    let pool = &fixture.first;
    let old = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    let new = sign_up(pool, "ana@example.com", None, NOW + 600)
        .await
        .unwrap();
    assert_eq!(
        confirm_post(pool, &old, NOW + 700).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(row(pool, "ana@example.com").await.unwrap().1, "pending");
    assert_eq!(
        confirm_post(pool, &new, NOW + 700).await,
        ConfirmDecision::Confirmed
    );
    assert_eq!(
        confirm_post(pool, &old, NOW + 800).await,
        ConfirmDecision::LinkDoesNotWork
    );
}

#[tokio::test]
async fn a_link_works_for_seven_days() {
    let fixture = Fixture::new("expiry").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    let late = NOW + 7 * 86_400;
    assert_eq!(
        confirm_post(pool, &token, late).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(row(pool, "ana@example.com").await.unwrap().1, "pending");
    assert_eq!(
        confirm_post(pool, &token, late - 1).await,
        ConfirmDecision::Confirmed
    );
}

#[tokio::test]
async fn an_old_confirmation_link_after_an_unsubscribe_never_subscribes_again() {
    let fixture = Fixture::new("after-unsubscribe").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(id), NOW + 2).await,
        UnsubscribeDecision::Unsubscribed
    );
    assert_eq!(
        confirm_post(pool, &token, NOW + 3).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(
        row(pool, "ana@example.com").await.unwrap().1,
        "unsubscribed"
    );
    let digest: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT token_digest FROM newsletter_subscribers")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(
        digest, None,
        "the table holds no confirmation digest any more"
    );
}

#[tokio::test]
async fn unsubscribe_while_pending_kills_the_confirmation_link() {
    let fixture = Fixture::new("pending-unsubscribe").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(id), NOW + 1).await,
        UnsubscribeDecision::Unsubscribed
    );
    assert_eq!(
        confirm_post(pool, &token, NOW + 2).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(
        row(pool, "ana@example.com").await.unwrap().1,
        "unsubscribed"
    );
}

#[tokio::test]
async fn an_unsubscribed_person_is_confirmed_again_only_by_a_new_confirmation() {
    let fixture = Fixture::new("again").await;
    let pool = &fixture.first;
    let first = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &first, NOW + 1).await;
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    unsubscribe_post(pool, &unsubscribe_query(id), NOW + 2).await;
    // Inside the 10 minutes of the first email: nothing is sent.
    assert_eq!(sign_up(pool, "ana@example.com", None, NOW + 3).await, None);
    assert_eq!(
        row(pool, "ana@example.com").await.unwrap().1,
        "unsubscribed"
    );
    let second = sign_up(pool, "ana@example.com", Some("Ana"), NOW + 600)
        .await
        .unwrap();
    // The new email changes no state: the row stays unsubscribed.
    assert_eq!(
        row(pool, "ana@example.com").await.unwrap().1,
        "unsubscribed"
    );
    let consent = Consent::new(Some("Ana"), "2026-12-v1").unwrap();
    assert_eq!(
        confirm_as(pool, &second, &consent, NOW + 601).await,
        ConfirmDecision::Confirmed
    );
    let (same_id, state, name) = row(pool, "ana@example.com").await.unwrap();
    let cleared: Option<i64> =
        sqlx::query_scalar("SELECT unsubscribed_at FROM newsletter_subscribers")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(cleared, None, "the confirm clears the unsubscribe time");
    assert_eq!(
        (same_id, state.as_str(), name.as_deref()),
        (id, "confirmed", Some("Ana"))
    );
}

#[tokio::test]
async fn a_repeated_unsubscribe_is_a_success_and_writes_nothing() {
    let fixture = Fixture::new("repeat-unsubscribe").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    let query = unsubscribe_query(id);
    assert_eq!(
        unsubscribe_post(pool, &query, NOW + 2).await,
        UnsubscribeDecision::Unsubscribed
    );
    let (before, writes) = (snapshot(pool).await, changes(pool).await);
    assert_eq!(
        unsubscribe_post(pool, &query, NOW + 3).await,
        UnsubscribeDecision::AlreadyUnsubscribed
    );
    assert_eq!(
        (snapshot(pool).await, changes(pool).await),
        (before, writes)
    );
    let at: i64 = sqlx::query_scalar("SELECT unsubscribed_at FROM newsletter_subscribers")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(at, NOW + 2, "the first time stays");
}
