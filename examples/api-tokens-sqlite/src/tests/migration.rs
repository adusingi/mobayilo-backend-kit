//! `sql::MIGRATION_0_7` on a database that the real schema of 0.6.0 made
//! (`schema_0_6_0.sql`, the text of the tag `v0.6.0`).

use super::*;
use crate::{list_tokens, migrate_0_7, revoke, set_permissions, touch};
use api_tokens::sql::TouchInterval;

const SCHEMA_0_6: &str = include_str!("schema_0_6_0.sql");

/// `CREATE_TOKEN` of 0.6.0 without its limit.
const INSERT_0_6: &str = "INSERT INTO api_tokens \
(app, principal, digest, hint, name, created_at) \
SELECT ?1, ?2, ?3, ?4, ?5, ?6 RETURNING id";

/// Stores a token of `principal` as 0.6.0 did: its id and the token.
async fn old_token(pool: &SqlitePool, principal: &str, name: &str) -> (i64, NewToken) {
    let token = format().generate().unwrap();
    let digest = sqlx::query_scalar(INSERT_0_6)
        .bind(APP)
        .bind(principal)
        .bind(digest_of(token.reveal()))
        .bind(token.hint().as_str().to_owned())
        .bind(name.to_owned())
        .bind(NOW - 1_000);
    (digest.fetch_one(pool).await.unwrap(), token)
}

fn digest_of(text: &str) -> Vec<u8> {
    use sha2::Digest;
    sha2::Sha256::digest(text.as_bytes()).to_vec()
}

/// Every column of 0.6.0 of every row, as one text per row.
async fn old_columns(pool: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT id || '|' || app || '|' || principal || '|' || hex(digest) || '|' || hint || '|' \
         || name || '|' || created_at || '|' || coalesce(last_used_at, '-') || '|' \
         || coalesce(revoked_at, '-') FROM api_tokens ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Name, type, NOT NULL and default of each column, in order.
async fn columns(pool: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT name || ' ' || type || ' ' || \"notnull\" || ' ' || coalesce(dflt_value, '-') \
         FROM pragma_table_info('api_tokens') ORDER BY cid",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn an_old_token_keeps_everything_and_has_no_permission() {
    let fixture = Fixture::with_schema("migration", SCHEMA_0_6).await;
    let pool = &fixture.first;
    let (used_id, used) = old_token(pool, "user-1", "used").await;
    let (_, unused) = old_token(pool, "user-1", "unused").await;
    let (revoked_id, revoked) = old_token(pool, "user-1", "revoked").await;
    // Last used a year ago, the nearest thing to "expired": the table has
    // no expiry.
    let old = "UPDATE api_tokens SET last_used_at = ?2 WHERE id = ?1";
    let year = 365 * 86_400;
    let old = sqlx::query(old).bind(used_id).bind(NOW - year);
    old.execute(pool).await.unwrap();
    assert_eq!(revoke(pool, APP, "user-1", revoked_id, NOW).await, Ok(1));
    let before = old_columns(pool).await;

    migrate_0_7(pool).await.unwrap();

    assert_eq!(old_columns(pool).await, before);
    for token in [&used, &unused] {
        let found = active(pool, APP, token.reveal()).await.unwrap();
        assert!(found.permissions().is_empty());
        assert!(!found.allows("read"));
    }
    assert!(active(pool, APP, revoked.reveal()).await.is_none());
    let listed = list_tokens(pool, APP, "user-1").await.unwrap();
    assert_eq!(listed.len(), 3);
    assert!(listed.iter().all(|token| token.permissions.is_empty()));

    // The owner gives a permission to one active token.
    let read = Permissions::new(["read"]).unwrap();
    let changed = set_permissions(pool, APP, "user-1", used_id, &read).await;
    assert_eq!(changed, Ok(1));
    let changed = set_permissions(pool, APP, "user-1", revoked_id, &read).await;
    assert_eq!(changed, Ok(0), "a revoked token stays as it is");
    let found = active(pool, APP, used.reveal()).await.unwrap();
    assert!(found.allows("read"));
    let touched = touch(pool, APP, &found, TouchInterval::default(), NOW).await;
    assert_eq!(touched, Ok(1));
    let other = active(pool, APP, unused.reveal()).await.unwrap();
    assert!(!other.allows("read"));
}

#[tokio::test]
async fn a_second_run_fails_and_changes_nothing() {
    let fixture = Fixture::with_schema("migration-twice", SCHEMA_0_6).await;
    let pool = &fixture.first;
    let (id, token) = old_token(pool, "user-1", "CI").await;
    migrate_0_7(pool).await.unwrap();
    let write = Permissions::new(["write"]).unwrap();
    let changed = set_permissions(pool, APP, "user-1", id, &write).await;
    assert_eq!(changed, Ok(1));
    let before = old_columns(pool).await;
    let again = migrate_0_7(pool).await;
    assert_eq!(again, Err(crate::HostError::Unavailable));
    assert_eq!(old_columns(pool).await, before);
    let found = active(pool, APP, token.reveal()).await.unwrap();
    assert!(found.allows("write"), "the permission stays");
}

#[tokio::test]
async fn a_migrated_table_has_the_columns_of_a_new_one() {
    let old = Fixture::with_schema("migration-columns", SCHEMA_0_6).await;
    migrate_0_7(&old.first).await.unwrap();
    let new = Fixture::new("migration-new").await;
    let columns = (columns(&old.first).await, columns(&new.first).await);
    assert_eq!(columns.0, columns.1);
    assert_eq!(columns.0.last().unwrap(), "permissions TEXT 1 ''");
}

#[tokio::test]
async fn the_order_of_the_update_is_migration_first() {
    let fixture = Fixture::with_schema("migration-order", SCHEMA_0_6).await;
    let pool = &fixture.first;
    let (_, before) = old_token(pool, "user-1", "before").await;
    // `SCHEMA` does not change a table that exists: no column, and the new
    // lookup fails instead of giving a right.
    initialize(pool).await.unwrap();
    let presented = format().parse(before.reveal()).unwrap();
    let found = find(pool, APP, &presented).await;
    assert!(matches!(found, Err(crate::HostError::Unavailable)));
    migrate_0_7(pool).await.unwrap();
    // The old program still creates tokens on the migrated table.
    let (_, after) = old_token(pool, "user-1", "after").await;
    let found = active(pool, APP, after.reveal()).await.unwrap();
    assert!(found.permissions().is_empty());
}
