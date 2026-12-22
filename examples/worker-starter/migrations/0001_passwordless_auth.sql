-- passwordless-auth storage contract of 0.1.0 and 0.2.0: `sql::SCHEMA` of
-- those releases. Never change the SQL: deployed databases ran it.
-- 0002_passwordless_auth_0_3.sql brings it to the schema of 0.3.0.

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
