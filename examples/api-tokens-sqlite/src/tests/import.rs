//! Import of digests that another system made with the same rule.

use super::*;
use crate::{authenticate, import, revoke};
use api_tokens::Error;
use api_tokens::sql::TouchInterval;
use sha2::{Digest, Sha256};

/// A token of another system with the same rule: the prefix and 32
/// base64url characters, stored as lower-case hex SHA-256 of the full text.
const OLD_TOKEN: &str = "app_live_0123456789abcdefghijklmnopqrstuv";

fn old_hex() -> String {
    Sha256::digest(OLD_TOKEN.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn run(pool: &SqlitePool, principal: &str) -> Result<bool, crate::HostError> {
    let hint = &OLD_TOKEN[..13];
    import(
        pool,
        format(),
        APP,
        principal,
        &old_hex(),
        hint,
        "old",
        NOW - 100,
    )
    .await
}

#[tokio::test]
async fn an_imported_digest_signs_in_with_the_old_token() {
    let fixture = Fixture::new("import").await;
    assert!(run(&fixture.first, "user-1").await.unwrap());
    let every = TouchInterval::default();
    let bearer = format!("Bearer {OLD_TOKEN}");
    let found = authenticate(
        &fixture.first,
        format(),
        APP,
        Some(&bearer),
        None,
        every,
        NOW,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(found.principal(), "user-1");
    let listed = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap();
    assert_eq!(
        (listed[0].hint.as_str(), listed[0].created_at),
        (&OLD_TOKEN[..13], NOW - 100)
    );
    assert_eq!(listed[0].last_used_at, Some(NOW));
}

#[tokio::test]
async fn a_second_import_changes_nothing() {
    let fixture = Fixture::new("import-twice").await;
    assert!(run(&fixture.first, "user-1").await.unwrap());
    let before = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap();
    assert!(!run(&fixture.first, "user-1").await.unwrap());
    assert!(
        !run(&fixture.second, "user-2").await.unwrap(),
        "not moved to another principal"
    );
    assert_eq!(
        crate::list_tokens(&fixture.first, APP, "user-1")
            .await
            .unwrap(),
        before
    );
    assert!(
        crate::list_tokens(&fixture.first, APP, "user-2")
            .await
            .unwrap()
            .is_empty()
    );
    let id = before[0].id;
    assert_eq!(
        revoke(&fixture.first, APP, "user-1", id, NOW)
            .await
            .unwrap(),
        1
    );
    assert!(!run(&fixture.first, "user-1").await.unwrap());
    assert!(
        active(&fixture.first, APP, OLD_TOKEN).await.is_none(),
        "a revoke stays"
    );
}

#[tokio::test]
async fn an_import_may_pass_the_limit_and_the_limit_then_refuses() {
    let fixture = Fixture::new("import-limit").await;
    made(&fixture.first, APP, "user-1", CreateMode::AtMost(1)).await;
    assert!(run(&fixture.first, "user-1").await.unwrap());
    assert_eq!(active_count(&fixture.first, APP, "user-1").await, 2);
    let refused = create_token(
        &fixture.first,
        format(),
        APP,
        "user-1",
        "CI",
        &NONE,
        CreateMode::AtMost(2),
        NOW,
    );
    assert!(refused.await.unwrap().is_none());
    let newest = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap()[0]
        .id;
    let mode = CreateMode::Replace {
        newest_seen: Some(newest),
    };
    made(&fixture.first, APP, "user-1", mode).await;
    assert_eq!(active_count(&fixture.first, APP, "user-1").await, 1);
}

#[tokio::test]
async fn a_bad_digest_or_hint_is_refused_before_the_database() {
    let fixture = Fixture::new("import-bad").await;
    let upper = old_hex().to_uppercase();
    let refused = import(
        &fixture.first,
        format(),
        APP,
        "user-1",
        &upper,
        "app_live_",
        "old",
        NOW,
    )
    .await;
    assert_eq!(
        refused,
        Err(crate::HostError::Refused(Error::InvalidDigest))
    );
    let refused = import(
        &fixture.first,
        format(),
        APP,
        "user-1",
        &old_hex(),
        OLD_TOKEN,
        "old",
        NOW,
    )
    .await;
    assert_eq!(refused, Err(crate::HostError::Refused(Error::InvalidInput)));
    assert!(
        crate::list_tokens(&fixture.first, APP, "user-1")
            .await
            .unwrap()
            .is_empty()
    );
}
