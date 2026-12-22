//! Requests at the same time: two `Replace`, creates against the limit,
//! and revoke against use.

use super::*;
use crate::{revoke, touch};
use api_tokens::sql::TouchInterval;

#[tokio::test]
async fn two_replace_calls_at_the_same_time_leave_one_active_token() {
    let fixture = Fixture::new("replace").await;
    for _ in 0..25 {
        let (first, second) = tokio::join!(
            made(&fixture.first, APP, "user-1", CreateMode::Replace),
            made(&fixture.second, APP, "user-1", CreateMode::Replace),
        );
        assert_eq!(active_count(&fixture.first, APP, "user-1").await, 1);
        let works = [
            active(&fixture.first, APP, first.reveal()).await.is_some(),
            active(&fixture.first, APP, second.reveal()).await.is_some(),
        ];
        assert_eq!(works.iter().filter(|works| **works).count(), 1, "{works:?}");
    }
}

#[tokio::test]
async fn creates_at_the_same_time_never_pass_the_limit() {
    let fixture = Fixture::new("limit").await;
    let mode = CreateMode::AtMost(2);
    let create = |pool| create_token(pool, format(), APP, "user-1", "CI", mode, NOW);
    let results = tokio::join!(
        create(&fixture.first),
        create(&fixture.second),
        create(&fixture.first),
        create(&fixture.second),
    );
    let results = [results.0, results.1, results.2, results.3];
    let stored = results
        .iter()
        .filter(|result| matches!(result, Ok(Some(_))))
        .count();
    assert_eq!(stored, 2);
    assert!(results.iter().all(Result::is_ok), "a refusal is Ok(None)");
    assert_eq!(active_count(&fixture.first, APP, "user-1").await, 2);
}

#[tokio::test]
async fn a_revoke_between_find_and_touch_wins() {
    let fixture = Fixture::new("revoke-use").await;
    let token = made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let found = active(&fixture.first, APP, token.reveal()).await.unwrap();
    let revoked = revoke(&fixture.second, APP, "user-1", found.id(), NOW).await;
    assert_eq!(revoked.unwrap(), 1);
    let touched = touch(
        &fixture.first,
        APP,
        &found,
        TouchInterval::default(),
        NOW + 1,
    )
    .await;
    assert_eq!(touched.unwrap(), 0, "a revoked token is never touched");
    assert!(active(&fixture.first, APP, token.reveal()).await.is_none());
    let listed = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap();
    assert_eq!(
        (listed[0].revoked_at, listed[0].last_used_at),
        (Some(NOW), None)
    );
}

#[tokio::test]
async fn revoke_and_use_at_the_same_time_end_revoked() {
    let fixture = Fixture::new("revoke-race").await;
    let every = TouchInterval::default();
    for round in 0..25 {
        let token = made(&fixture.first, APP, "user-1", CreateMode::AtMost(50)).await;
        let id = active(&fixture.first, APP, token.reveal())
            .await
            .unwrap()
            .id();
        let (used, revoked) = tokio::join!(
            crate::authenticate(
                &fixture.first,
                format(),
                APP,
                None,
                Some(token.reveal()),
                every,
                NOW
            ),
            revoke(&fixture.second, APP, "user-1", id, NOW),
        );
        assert_eq!(revoked.unwrap(), 1, "round {round}");
        assert!(used.is_ok(), "round {round}");
        assert!(active(&fixture.first, APP, token.reveal()).await.is_none());
        assert!(active(&fixture.second, APP, token.reveal()).await.is_none());
    }
}
