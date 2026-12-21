//! Concurrent redemption, lock-wait expiry and replay after restart.

use super::*;
use crate::{RedeemOutcome, redeem_and_rotate};
use passwordless_auth::Refusal;

#[tokio::test]
async fn independent_connections_code_code_race_creates_one_session() {
    let fixture = Fixture::new("code-code").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let first = redeem_and_rotate(
        &fixture.first,
        &key,
        request(&record, Proof::Code(secrets.code()), &session),
    );
    let second = redeem_and_rotate(
        &fixture.second,
        &key,
        request(&record, Proof::Code(secrets.code()), &session),
    );
    let (first, second) = tokio::join!(first, second);
    assert_eq!(
        usize::from(matches!(first, RedeemOutcome::Authenticated(_)))
            + usize::from(matches!(second, RedeemOutcome::Authenticated(_))),
        1
    );
    assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
}

#[tokio::test]
async fn independent_connections_code_link_race_creates_one_session() {
    let fixture = Fixture::new("code-link").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let first = redeem_and_rotate(
        &fixture.first,
        &key,
        request(&record, Proof::Code(secrets.code()), &session),
    );
    let second = redeem_and_rotate(
        &fixture.second,
        &key,
        request(&record, Proof::Link(secrets.link_token()), &session),
    );
    let (first, second) = tokio::join!(first, second);
    assert_eq!(
        usize::from(matches!(first, RedeemOutcome::Authenticated(_)))
            + usize::from(matches!(second, RedeemOutcome::Authenticated(_))),
        1
    );
    assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
}

#[tokio::test]
async fn concurrent_wrong_attempts_are_both_durable() {
    let fixture = Fixture::new("wrong-attempts").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let wrong_first = if secrets.code() == "000000" {
        "000001"
    } else {
        "000000"
    };
    let wrong_second = if secrets.code() == "111111" {
        "111112"
    } else {
        "111111"
    };
    let key = keys();
    let first = redeem_and_rotate(
        &fixture.first,
        &key,
        request(&record, Proof::Code(wrong_first), &session),
    );
    let second = redeem_and_rotate(
        &fixture.second,
        &key,
        request(&record, Proof::Code(wrong_second), &session),
    );
    let _ = tokio::join!(first, second);
    let attempts: i64 =
        sqlx::query_scalar("SELECT attempts FROM passwordless_challenges WHERE identifier = ?")
            .bind(record.identifier())
            .fetch_one(&fixture.first)
            .await
            .unwrap();
    assert_eq!(attempts, 2);
}

#[tokio::test]
async fn expiry_during_begin_immediate_lock_wait_refuses() {
    let fixture = Fixture::new("lock-expiry").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(1)).await;
    let blocker = fixture.first.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let key = keys();
    let redeem = redeem_and_rotate(
        &fixture.second,
        &key,
        request(&record, Proof::Code(secrets.code()), &session),
    );
    tokio::pin!(redeem);
    tokio::select! {
        _ = &mut redeem => panic!("redemption did not wait for the write lock"),
        _ = tokio::time::sleep(Duration::from_millis(1200)) => {}
    }
    blocker.commit().await.unwrap();
    assert!(matches!(
        redeem.await,
        RedeemOutcome::Refused(Refusal::Expired)
    ));
    assert_eq!(counts(&fixture.first, &record).await, (0, 1, 0));
}

#[tokio::test]
async fn restart_preserves_replay_rejection() {
    let fixture = Fixture::new("restart").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let first = redeem_and_rotate(
        &fixture.first,
        &keys(),
        request(&record, Proof::Link(secrets.link_token()), &session),
    )
    .await;
    assert!(matches!(first, RedeemOutcome::Authenticated(_)));
    fixture.first.close().await;
    fixture.second.close().await;
    let reopened = fixture.reopen().await;
    let replay = redeem_and_rotate(
        &reopened,
        &keys(),
        request(&record, Proof::Link(secrets.link_token()), &session),
    )
    .await;
    assert!(matches!(replay, RedeemOutcome::Refused(Refusal::Consumed)));
    reopened.close().await;
}
