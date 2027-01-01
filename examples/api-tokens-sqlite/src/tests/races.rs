//! Requests at the same time: creates against the limit, and revoke
//! against use (two replaces: `replace.rs`).

use super::*;
use crate::{revoke, touch};
use api_tokens::sql::TouchInterval;

#[tokio::test]
async fn creates_at_the_same_time_never_pass_the_limit() {
    let fixture = Fixture::new("limit").await;
    let mode = CreateMode::AtMost(2);
    let create = |pool| create_token(pool, format(), APP, "user-1", "CI", &NONE, mode, NOW);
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
