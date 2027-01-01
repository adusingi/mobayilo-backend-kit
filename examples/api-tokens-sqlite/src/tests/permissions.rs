//! Permissions on real SQLite: a create stores them, the lookup and the
//! list give them, and only the owner changes them, on an active token.

use super::*;
use crate::{create_token, list_tokens, revoke, set_permissions};

fn set(names: &[&str]) -> Permissions {
    Permissions::new(names).unwrap()
}

/// Creates a token of `user-1` with these permissions: its id and text.
async fn with(pool: &SqlitePool, names: &[&str], mode: CreateMode) -> (i64, NewToken) {
    let names = set(names);
    let created = create_token(pool, format(), APP, "user-1", "CI", &names, mode, NOW);
    created.await.unwrap().unwrap()
}

/// The stored permissions of each token of `user-1`, newest first.
async fn listed(pool: &SqlitePool) -> Vec<String> {
    let tokens = list_tokens(pool, APP, "user-1").await.unwrap();
    let text = |t: &crate::TokenInfo| t.permissions.as_str().to_owned();
    tokens.iter().map(text).collect()
}

#[tokio::test]
async fn a_token_has_exactly_the_permissions_of_its_create() {
    let fixture = Fixture::new("permissions").await;
    let pool = &fixture.first;
    let (first_id, first) = with(pool, &["write", "read"], CreateMode::AtMost(5)).await;
    let (_, bare) = with(pool, &[], CreateMode::AtMost(5)).await;
    let found = active(pool, APP, first.reveal()).await.unwrap();
    assert!(found.allows("read") && found.allows("write") && !found.allows("publish"));
    let found = active(pool, APP, bare.reveal()).await.unwrap();
    assert!(found.permissions().is_empty());
    assert_eq!(listed(pool).await, ["", "read write"]);
    // A replace stores what it was given, and copies nothing.
    let mode = CreateMode::Replace {
        newest_seen: Some(first_id + 1),
    };
    let (_, newest) = with(pool, &["publish"], mode).await;
    let found = active(pool, APP, newest.reveal()).await.unwrap();
    assert_eq!(found.permissions().as_str(), "publish");
}

#[tokio::test]
async fn a_change_holds_from_the_next_request_and_replaces_the_whole_set() {
    let fixture = Fixture::new("permissions-change").await;
    let pool = &fixture.first;
    let (id, token) = with(pool, &["read"], CreateMode::AtMost(5)).await;
    let (_, other) = with(pool, &["read"], CreateMode::AtMost(5)).await;
    for names in [&["publish", "write"][..], &[]] {
        let changed = set_permissions(pool, APP, "user-1", id, &set(names)).await;
        assert_eq!(changed, Ok(1));
        let found = active(&fixture.second, APP, token.reveal()).await.unwrap();
        assert_eq!(found.permissions(), &set(names));
    }
    let other = active(pool, APP, other.reveal()).await.unwrap();
    assert!(other.allows("read"), "the other token keeps its own");
}

#[tokio::test]
async fn only_the_owner_of_the_token_changes_it() {
    let fixture = Fixture::new("permissions-owner").await;
    let pool = &fixture.first;
    let (id, _) = with(pool, &["read"], CreateMode::AtMost(5)).await;
    let all = set(&["publish", "read", "write"]);
    for (app, principal, id) in [
        (APP, "user-2", id),
        ("app-b", "user-1", id),
        (APP, "user-1", id + 1),
    ] {
        let changed = set_permissions(pool, app, principal, id, &all).await;
        assert_eq!(changed, Ok(0), "{app} {principal} {id}");
    }
    assert_eq!(listed(pool).await, ["read"]);
}

#[tokio::test]
async fn a_revoked_token_is_not_changed() {
    let fixture = Fixture::new("permissions-revoked").await;
    let pool = &fixture.first;
    let (id, _) = with(pool, &["read"], CreateMode::AtMost(5)).await;
    assert_eq!(revoke(pool, APP, "user-1", id, NOW).await, Ok(1));
    let changed = set_permissions(pool, APP, "user-1", id, &set(&["write"])).await;
    assert_eq!(changed, Ok(0));
    assert_eq!(listed(pool).await, ["read"], "the list shows what it had");
}

#[tokio::test]
async fn a_damaged_row_still_signs_in_and_may_do_nothing() {
    let fixture = Fixture::new("permissions-damaged").await;
    let pool = &fixture.first;
    let (_, token) = with(pool, &["read"], CreateMode::AtMost(5)).await;
    for damaged in ["read  write", "write read", "read;write", "READ"] {
        let update = sqlx::query("UPDATE api_tokens SET permissions = ?1");
        update.bind(damaged).execute(pool).await.unwrap();
        let found = active(pool, APP, token.reveal()).await.unwrap();
        assert!(found.permissions().is_empty(), "{damaged}");
        assert_eq!(listed(pool).await, [""], "{damaged}");
    }
}
