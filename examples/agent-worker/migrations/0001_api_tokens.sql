-- `api_tokens::sql::SCHEMA`; a test compares them.
CREATE TABLE IF NOT EXISTS api_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    digest BLOB NOT NULL UNIQUE CHECK(typeof(digest) = 'blob' AND length(digest) = 32),
    hint TEXT NOT NULL,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL CHECK(created_at >= 0),
    last_used_at INTEGER CHECK(last_used_at IS NULL OR last_used_at >= 0),
    revoked_at INTEGER CHECK(revoked_at IS NULL OR revoked_at >= 0),
    permissions TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS api_tokens_principal
    ON api_tokens(app, principal, revoked_at);
