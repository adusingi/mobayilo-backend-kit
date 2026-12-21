//! The schema of the storage contract.

/// The tables and indexes, for a D1 migration or a SQLite start-up.
///
/// - `passwordless_challenges`: one row per challenge, with keyed digests
///   only. `claim_digest` is the token digest of the session that a
///   redemption created; it links the statements of one redemption batch.
/// - `browser_sessions`: sessions by SHA-256 digest of the token (never the
///   token). A row with `authenticated_at IS NULL` is the pending session of
///   a browser that asked for a code; it is the browser binding.
/// - `authentication_causes`: at most one session per challenge.
/// - `passwordless_sends`: the send log for [`crate::SendLimits`], by keyed
///   digest of the address and of the client (never the raw values).
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS passwordless_challenges (
    app TEXT NOT NULL,
    purpose TEXT NOT NULL,
    identifier TEXT NOT NULL,
    principal TEXT NOT NULL,
    revision INTEGER NOT NULL,
    code_digest BLOB NOT NULL CHECK(length(code_digest) = 32),
    link_digest BLOB NOT NULL CHECK(length(link_digest) = 32),
    expires_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL,
    attempt_limit INTEGER NOT NULL,
    consumed_at INTEGER,
    claim_digest BLOB UNIQUE CHECK(claim_digest IS NULL OR length(claim_digest) = 32),
    PRIMARY KEY(app, purpose, identifier)
);
CREATE INDEX IF NOT EXISTS passwordless_challenges_pending
    ON passwordless_challenges(app, purpose, principal) WHERE consumed_at IS NULL;
CREATE TABLE IF NOT EXISTS browser_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    token_digest BLOB NOT NULL UNIQUE CHECK(length(token_digest) = 32),
    csrf_state BLOB NOT NULL CHECK(length(csrf_state) = 32),
    authorized INTEGER NOT NULL CHECK(authorized IN (0, 1)),
    expires_at INTEGER NOT NULL,
    retired_at INTEGER,
    authenticated_at INTEGER
);
CREATE TABLE IF NOT EXISTS authentication_causes (
    app TEXT NOT NULL,
    challenge_id TEXT NOT NULL,
    session_id INTEGER NOT NULL UNIQUE REFERENCES browser_sessions(id),
    PRIMARY KEY(app, challenge_id)
);
CREATE TABLE IF NOT EXISTS passwordless_sends (
    app TEXT NOT NULL,
    address_digest BLOB NOT NULL CHECK(length(address_digest) = 32),
    client_digest BLOB NOT NULL CHECK(length(client_digest) = 32),
    sent_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS passwordless_sends_address
    ON passwordless_sends(app, address_digest, sent_at);
CREATE INDEX IF NOT EXISTS passwordless_sends_client
    ON passwordless_sends(app, client_digest, sent_at);
"#;
