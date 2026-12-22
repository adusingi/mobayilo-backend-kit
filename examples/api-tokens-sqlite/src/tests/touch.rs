//! "Last used" is written at most once per interval, also at the same time.

use super::*;
use crate::touch;
use api_tokens::sql::TouchInterval;

async fn last_used(pool: &SqlitePool, principal: &str) -> Option<i64> {
    crate::list_tokens(pool, APP, principal).await.unwrap()[0].last_used_at
}

#[tokio::test]
async fn touches_at_the_same_time_write_once() {
    let fixture = Fixture::new("touch-race").await;
    let token = made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let found = active(&fixture.first, APP, token.reveal()).await.unwrap();
    let every = TouchInterval::default();
    let (first, second) = tokio::join!(
        touch(&fixture.first, APP, &found, every, NOW),
        touch(&fixture.second, APP, &found, every, NOW + 1),
    );
    assert_eq!(first.unwrap() + second.unwrap(), 1);
}

#[tokio::test]
async fn the_guard_holds_also_for_a_stale_read() {
    let fixture = Fixture::new("touch-stale").await;
    let token = made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let every = TouchInterval::default();
    // Both requests read the row before either wrote: the crate cannot skip.
    let stale = active(&fixture.first, APP, token.reveal()).await.unwrap();
    assert_eq!(
        touch(&fixture.first, APP, &stale, every, NOW)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        touch(&fixture.second, APP, &stale, every, NOW + 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(last_used(&fixture.first, "user-1").await, Some(NOW));
    let fresh = active(&fixture.first, APP, token.reveal()).await.unwrap();
    assert!(
        api_tokens::sql::touch(APP, &fresh, every, NOW + 3_599)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        touch(&fixture.first, APP, &fresh, every, NOW + 3_600)
            .await
            .unwrap(),
        1
    );
    assert_eq!(last_used(&fixture.first, "user-1").await, Some(NOW + 3_600));
}
