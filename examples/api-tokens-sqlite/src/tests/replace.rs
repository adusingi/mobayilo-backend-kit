//! The guarded replace on real SQLite: it stores and revokes only while the
//! newest active token is the one that the owner saw, also when two
//! replaces of one page run at the same time.

use super::*;
use crate::list_tokens;

/// The id of the newest active token of `user-1`, as a page shows it.
async fn newest(pool: &SqlitePool) -> Option<i64> {
    let listed = list_tokens(pool, APP, "user-1").await.unwrap();
    listed
        .iter()
        .find(|token| token.revoked_at.is_none())
        .map(|token| token.id)
}

/// A replace of the page that saw `newest_seen`: the new token, or `None`.
async fn replace(pool: &SqlitePool, newest_seen: Option<i64>) -> Option<NewToken> {
    let mode = CreateMode::Replace { newest_seen };
    create_token(pool, format(), APP, "user-1", "CI", &NONE, mode, NOW)
        .await
        .unwrap()
        .map(|(_, token)| token)
}

#[tokio::test]
async fn two_replaces_of_one_page_at_the_same_time_store_one_token() {
    let fixture = Fixture::new("replace").await;
    made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    for round in 0..25 {
        let seen = newest(&fixture.first).await;
        let (first, second) = tokio::join!(
            replace(&fixture.first, seen),
            replace(&fixture.second, seen),
        );
        let stored: Vec<NewToken> = [first, second].into_iter().flatten().collect();
        assert_eq!(stored.len(), 1, "round {round}");
        assert_eq!(active_count(&fixture.first, APP, "user-1").await, 1);
        assert!(
            active(&fixture.first, APP, stored[0].reveal())
                .await
                .is_some()
        );
        assert_ne!(newest(&fixture.first).await, seen);
    }
    let rows = list_tokens(&fixture.first, APP, "user-1").await.unwrap();
    assert_eq!(rows.len(), 26, "a refused replace stored no row");
}

#[tokio::test]
async fn a_replace_of_a_stale_page_stores_and_revokes_nothing() {
    let fixture = Fixture::new("replace-stale").await;
    let old = made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let seen = newest(&fixture.first).await;
    // Another request creates a newer token after the page was shown.
    let newer = made(&fixture.second, APP, "user-1", CreateMode::AtMost(5)).await;
    assert!(replace(&fixture.first, seen).await.is_none());
    // A page that saw no token while one is active is stale too.
    assert!(replace(&fixture.first, None).await.is_none());
    for token in [&old, &newer] {
        assert!(active(&fixture.first, APP, token.reveal()).await.is_some());
    }
    assert_eq!(
        list_tokens(&fixture.first, APP, "user-1")
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn a_replace_after_the_seen_token_was_revoked_stores_nothing() {
    let fixture = Fixture::new("replace-revoked").await;
    made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let seen = newest(&fixture.first).await;
    crate::revoke_all(&fixture.second, APP, "user-1", NOW)
        .await
        .unwrap();
    assert!(replace(&fixture.first, seen).await.is_none());
    assert_eq!(active_count(&fixture.first, APP, "user-1").await, 0);
    // The page shown again sees no active token, and that replace stores.
    assert!(replace(&fixture.first, None).await.is_some());
    assert_eq!(active_count(&fixture.first, APP, "user-1").await, 1);
}

#[tokio::test]
async fn a_replace_revokes_every_older_active_token_and_keeps_other_principals() {
    let fixture = Fixture::new("replace-older").await;
    for _ in 0..3 {
        made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    }
    let other = made(&fixture.first, APP, "user-2", CreateMode::AtMost(5)).await;
    let stored = replace(&fixture.first, newest(&fixture.first).await).await;
    assert!(stored.is_some());
    assert_eq!(active_count(&fixture.first, APP, "user-1").await, 1);
    assert!(active(&fixture.first, APP, other.reveal()).await.is_some());
}

#[tokio::test]
async fn a_second_run_of_the_same_batch_never_revokes_a_newer_token() {
    let fixture = Fixture::new("replace-retry").await;
    made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let seen = newest(&fixture.first).await;
    let token = format().generate().unwrap();
    let mode = CreateMode::Replace { newest_seen: seen };
    let batch = api_tokens::sql::create(APP, "user-1", &token, "CI", &NONE, mode, NOW).unwrap();
    let first = crate::run_batch(&fixture.first, batch.statements())
        .await
        .unwrap();
    assert_eq!(first[0].len(), 1, "stored");
    // Another request makes a newer token; then the same batch runs again
    // (a retry after a lost reply).
    let newer = made(&fixture.second, APP, "user-1", CreateMode::AtMost(5)).await;
    let again = crate::run_batch(&fixture.first, batch.statements())
        .await
        .unwrap();
    assert!(again[0].is_empty(), "nothing stored the second time");
    for text in [token.reveal(), newer.reveal()] {
        assert!(active(&fixture.first, APP, text).await.is_some());
    }
}
