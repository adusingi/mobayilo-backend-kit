//! The schema of the storage contract.

/// The tables and indexes, for a D1 migration or a SQLite start-up.
///
/// - `passwordless_challenges`: one row per challenge, with keyed digests
///   only. `session_digest` is the SHA-256 of the asking browser's pending
///   token: the browser binding, and the pending session itself (there is
///   no pending row in `browser_sessions`). `attempts` counts code proofs
///   and `link_attempts` link proofs, each against its own limit, so link
///   guesses by challenge id cannot use up the code of the browser that
///   asked. `link_lookup` is the SHA-256 of the 256-bit link token: only
///   a holder of the whole link can open its confirm page (like a session
///   token, it is found by its hash; it cannot be guessed). `confirm_digest` is the SHA-256 of the one-time nonce of the
///   newest link confirm page. `reservation` is the marker of
///   the last reserved attempt. `claim_digest` is the token digest of the
///   session that a redemption created; it links the statements of one
///   redemption batch.
/// - `browser_sessions`: signed-in sessions by SHA-256 digest of the token
///   (never the token).
/// - `authentication_causes`: at most one session per challenge.
/// - `passwordless_sends`: the send log for [`crate::SendLimits`], by keyed
///   digest of the address, the client and the principal (never the raw
///   values), with the challenge that each send issued and whether its
///   email carries a code (`with_code`; the index `passwordless_sends_codes`
///   serves the app-wide code count). A link-only challenge has
///   `attempt_limit = 0`, so no code is ever compared for it.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS passwordless_challenges (
    app TEXT NOT NULL,
    purpose TEXT NOT NULL,
    identifier TEXT NOT NULL,
    principal TEXT NOT NULL,
    revision INTEGER NOT NULL,
    code_digest BLOB NOT NULL CHECK(length(code_digest) = 32),
    link_digest BLOB NOT NULL CHECK(length(link_digest) = 32),
    link_lookup BLOB NOT NULL UNIQUE CHECK(length(link_lookup) = 32),
    session_digest BLOB NOT NULL UNIQUE CHECK(length(session_digest) = 32),
    expires_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL CHECK(attempts >= 0 AND attempts <= attempt_limit),
    attempt_limit INTEGER NOT NULL CHECK(attempt_limit >= 0),
    link_attempts INTEGER NOT NULL
        CHECK(link_attempts >= 0 AND link_attempts <= link_attempt_limit),
    link_attempt_limit INTEGER NOT NULL CHECK(link_attempt_limit >= 1),
    consumed_at INTEGER,
    claim_digest BLOB UNIQUE CHECK(claim_digest IS NULL OR length(claim_digest) = 32),
    reservation INTEGER,
    confirm_digest BLOB CHECK(confirm_digest IS NULL OR length(confirm_digest) = 32),
    PRIMARY KEY(app, purpose, identifier)
);
CREATE TABLE IF NOT EXISTS browser_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    token_digest BLOB NOT NULL UNIQUE CHECK(length(token_digest) = 32),
    csrf_state BLOB NOT NULL CHECK(length(csrf_state) = 32),
    authorized INTEGER NOT NULL CHECK(authorized IN (0, 1)),
    expires_at INTEGER NOT NULL,
    retired_at INTEGER,
    authenticated_at INTEGER NOT NULL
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
    principal_digest BLOB NOT NULL CHECK(length(principal_digest) = 32),
    sent_at INTEGER NOT NULL,
    challenge_id TEXT NOT NULL,
    with_code INTEGER NOT NULL CHECK(with_code IN (0, 1))
);
CREATE INDEX IF NOT EXISTS passwordless_sends_address
    ON passwordless_sends(app, address_digest, sent_at);
CREATE INDEX IF NOT EXISTS passwordless_sends_client
    ON passwordless_sends(app, client_digest, sent_at);
CREATE INDEX IF NOT EXISTS passwordless_sends_principal
    ON passwordless_sends(app, principal_digest, sent_at);
CREATE INDEX IF NOT EXISTS passwordless_sends_codes
    ON passwordless_sends(app, with_code, sent_at);
CREATE INDEX IF NOT EXISTS passwordless_sends_challenge
    ON passwordless_sends(app, challenge_id);
"#;
