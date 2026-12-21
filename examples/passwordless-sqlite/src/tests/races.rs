//! Concurrent redemption, lock-wait expiry and replay after restart.

use super::*;
use crate::{RedeemOutcome, redeem_and_rotate};

fn signed_in(outcomes: &[&RedeemOutcome]) -> usize {
    outcomes
        .iter()
        .filter(|outcome| matches!(outcome, RedeemOutcome::Authenticated(_)))
        .count()
}

#[tokio::test]
async fn independent_connections_code_code_race_creates_one_session() {
    let fixture = Fixture::new("code-code").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let right = issued.secrets.code().unwrap();
    let (first, second) = tokio::join!(
        redeem_and_rotate(&fixture.first, &key, code(&issued, right)),
        redeem_and_rotate(&fixture.second, &key, code(&issued, right)),
    );
    assert_eq!(signed_in(&[&first, &second]), 1);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}

#[tokio::test]
async fn independent_connections_code_link_race_creates_one_session() {
    let fixture = Fixture::new("code-link").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let page = confirm(&fixture.first, &issued).await;
    let (first, second) = tokio::join!(
        redeem_and_rotate(
            &fixture.first,
            &key,
            code(&issued, issued.secrets.code().unwrap())
        ),
        redeem_and_rotate(&fixture.second, &key, link(&issued, &page)),
    );
    assert_eq!(signed_in(&[&first, &second]), 1);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}

#[tokio::test]
async fn concurrent_wrong_attempts_are_both_durable() {
    let fixture = Fixture::new("wrong-attempts").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let wrong_first = wrong_code(issued.secrets.code().unwrap(), 0);
    let wrong_second = wrong_code(issued.secrets.code().unwrap(), 1);
    let key = keys();
    let _ = tokio::join!(
        redeem_and_rotate(&fixture.first, &key, code(&issued, &wrong_first)),
        redeem_and_rotate(&fixture.second, &key, code(&issued, &wrong_second)),
    );
    assert_eq!(attempts(&fixture.first, &issued).await, 2);
}

#[tokio::test]
async fn expiry_during_a_lock_wait_refuses() {
    let fixture = Fixture::new("lock-expiry").await;
    let issued = prepared(&fixture, Duration::from_secs(1)).await;
    let blocker = fixture.first.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let key = keys();
    let redeem = redeem_and_rotate(
        &fixture.second,
        &key,
        code(&issued, issued.secrets.code().unwrap()),
    );
    tokio::pin!(redeem);
    tokio::select! {
        _ = &mut redeem => panic!("redemption did not wait for the write lock"),
        _ = tokio::time::sleep(Duration::from_millis(1200)) => {}
    }
    blocker.commit().await.unwrap();
    assert!(matches!(redeem.await, RedeemOutcome::Refused));
    assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
}

#[tokio::test]
async fn restart_preserves_replay_rejection() {
    let fixture = Fixture::new("restart").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let page = confirm(&fixture.first, &issued).await;
    let first = redeem_and_rotate(&fixture.first, &keys(), link(&issued, &page)).await;
    assert!(matches!(first, RedeemOutcome::Authenticated(_)));
    fixture.first.close().await;
    fixture.second.close().await;
    let reopened = fixture.reopen().await;
    let replay = redeem_and_rotate(&reopened, &keys(), link(&issued, &page)).await;
    assert!(matches!(replay, RedeemOutcome::Refused));
    reopened.close().await;
}
