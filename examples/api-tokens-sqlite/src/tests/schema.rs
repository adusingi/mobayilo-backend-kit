//! The `CHECK` of `api_tokens::sql::SCHEMA` on the digest: a row that a
//! host writes by hand (or through a driver that binds the wrong type) can
//! hold only a 32-byte BLOB, never text and never another length.

use super::*;

/// An insert with every column but the digest, which is `?1`.
const INSERT: &str = "INSERT INTO api_tokens (app, principal, digest, hint, name, created_at) \
VALUES ('app-a', 'user-1', ?1, 'app_live_', 'by hand', 0)";

/// Whether a row with a BLOB digest of `bytes` bytes is stored.
async fn blob_stored(pool: &SqlitePool, bytes: usize) -> bool {
    let digest = vec![7_u8; bytes];
    sqlx::query(INSERT).bind(digest).execute(pool).await.is_ok()
}

/// Whether a row with the text `digest` (32 characters) is stored.
async fn text_stored(pool: &SqlitePool, digest: &str) -> bool {
    sqlx::query(INSERT)
        .bind(digest.to_owned())
        .execute(pool)
        .await
        .is_ok()
}

#[tokio::test]
async fn the_schema_stores_only_a_32_byte_blob_digest() {
    let fixture = Fixture::new("schema").await;
    let pool = &fixture.first;
    assert!(!blob_stored(pool, 31).await, "31 bytes");
    assert!(!blob_stored(pool, 33).await, "33 bytes");
    assert!(!blob_stored(pool, 0).await, "empty");
    assert!(
        !text_stored(pool, &"a".repeat(32)).await,
        "32 characters of text"
    );
    assert!(blob_stored(pool, 32).await, "32 bytes");
}
