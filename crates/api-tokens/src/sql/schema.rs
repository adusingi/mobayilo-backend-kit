//! The schema of the storage contract.

/// The table and its index, for a D1 migration or a SQLite start-up.
///
/// `api_tokens` has one row per token, active or revoked:
///
/// - `app`, `principal`: who owns the token. Every statement filters by
///   both or by `app` and the digest.
/// - `digest`: the SHA-256 of the full token text, as a 32-byte BLOB, unique
///   in the table (in every app). The token text is never stored.
/// - `hint`: the prefix and the first characters of the secret, for lists.
/// - `name`: the owner's name for the token.
/// - `created_at`, `last_used_at`, `revoked_at`: Unix seconds; a token is
///   active while `revoked_at` is `NULL`.
///
/// The index `api_tokens_principal` serves the limit count, the list and
/// the revoke of one principal.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS api_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    digest BLOB NOT NULL UNIQUE CHECK(typeof(digest) = 'blob' AND length(digest) = 32),
    hint TEXT NOT NULL,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL CHECK(created_at >= 0),
    last_used_at INTEGER CHECK(last_used_at IS NULL OR last_used_at >= 0),
    revoked_at INTEGER CHECK(revoked_at IS NULL OR revoked_at >= 0)
);
CREATE INDEX IF NOT EXISTS api_tokens_principal
    ON api_tokens(app, principal, revoked_at);
"#;
