//! Statements for the challenge life cycle and the session rotation.

use super::{Statement, Value, revision};
use crate::{ChallengeRecord, ConsumeProposal};

/// Issue, step 1: retires every pending challenge of the principal, so that
/// only the newest code works. `?1` app, `?2` purpose, `?3` principal, `?4` now.
pub const SUPERSEDE_CHALLENGES: &str = "UPDATE passwordless_challenges \
SET consumed_at = ?4, revision = revision + 1 \
WHERE app = ?1 AND purpose = ?2 AND principal = ?3 AND consumed_at IS NULL";

/// Issue, step 2: inserts a new challenge. `?1` app, `?2` purpose,
/// `?3` identifier, `?4` principal, `?5` code digest, `?6` link digest,
/// `?7` expires at, `?8` attempt limit.
pub const INSERT_CHALLENGE: &str = "INSERT INTO passwordless_challenges \
(app, purpose, identifier, principal, revision, code_digest, link_digest, \
expires_at, attempts, attempt_limit, consumed_at, claim_digest) \
VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, 0, ?8, NULL, NULL)";

/// Loads one challenge for [`crate::evaluate`]. A read only: it authorizes
/// nothing, because every write repeats its checks. `?1` app, `?2` purpose,
/// `?3` identifier.
pub const SELECT_CHALLENGE: &str = "SELECT app, principal, purpose, identifier, \
revision, code_digest, link_digest, expires_at, attempts, attempt_limit, consumed_at \
FROM passwordless_challenges WHERE app = ?1 AND purpose = ?2 AND identifier = ?3";

/// Records one wrong proof. Zero rows means another request changed the row
/// first: report a refusal and do not reveal the evaluation. `?1` app,
/// `?2` purpose, `?3` identifier, `?4` expected revision, `?5` now.
/// Returns the new `attempts`.
pub const RECORD_WRONG_ATTEMPT: &str = "UPDATE passwordless_challenges \
SET attempts = attempts + 1, revision = revision + 1 \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND revision = ?4 \
AND consumed_at IS NULL AND expires_at > ?5 AND attempts < attempt_limit \
RETURNING attempts";

/// Redeem, step 1: the claim. Consumes the challenge only if it is still
/// unconsumed, unexpired, has attempts left, has the expected revision, and
/// the browser's current session is valid for the same app and principal
/// (the browser binding). `?1` app, `?2` purpose, `?3` identifier,
/// `?4` expected revision, `?5` now, `?6` new session token digest,
/// `?7` current session token digest. Returns the principal; one row means
/// the redemption succeeded.
pub const CONSUME_CHALLENGE: &str = "UPDATE passwordless_challenges \
SET consumed_at = ?5, revision = revision + 1, claim_digest = ?6 \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND revision = ?4 \
AND consumed_at IS NULL AND expires_at > ?5 AND attempts < attempt_limit \
AND EXISTS (SELECT 1 FROM browser_sessions AS s \
WHERE s.app = passwordless_challenges.app \
AND s.principal = passwordless_challenges.principal \
AND s.token_digest = ?7 AND s.authorized = 1 \
AND s.retired_at IS NULL AND s.expires_at > ?5) \
RETURNING principal";

/// Redeem, step 2: inserts the signed-in session, only for the claim of
/// step 1. Its expiry is the earlier of the requested expiry and the current
/// session's expiry. `?1` app, `?2` purpose, `?3` identifier, `?4` new session
/// token digest, `?5` new CSRF state, `?6` requested expiry, `?7` now,
/// `?8` current session token digest. Returns `id` and `expires_at`.
pub const INSERT_SIGNED_IN_SESSION: &str = "INSERT INTO browser_sessions \
(app, principal, token_digest, csrf_state, authorized, expires_at, authenticated_at) \
SELECT c.app, c.principal, c.claim_digest, ?5, 1, min(?6, s.expires_at), ?7 \
FROM passwordless_challenges AS c \
JOIN browser_sessions AS s ON s.app = c.app AND s.token_digest = ?8 \
WHERE c.app = ?1 AND c.purpose = ?2 AND c.identifier = ?3 AND c.claim_digest = ?4 \
AND s.retired_at IS NULL \
RETURNING id, expires_at";

/// Redeem, step 3: records the challenge as the cause of the new session.
/// The primary key allows one session per challenge; a second insert fails
/// the whole batch. `?1` app, `?2` purpose, `?3` identifier, `?4` new session
/// token digest.
pub const INSERT_AUTHENTICATION_CAUSE: &str = "INSERT INTO authentication_causes \
(app, challenge_id, session_id) \
SELECT c.app, c.identifier, s.id FROM passwordless_challenges AS c \
JOIN browser_sessions AS s ON s.app = c.app AND s.token_digest = c.claim_digest \
WHERE c.app = ?1 AND c.purpose = ?2 AND c.identifier = ?3 AND c.claim_digest = ?4";

/// Redeem, step 4: retires the browser's previous session, only for the
/// claim of step 1 (a new token after sign-in stops session fixation).
/// `?1` app, `?2` purpose, `?3` identifier, `?4` new session token digest,
/// `?5` now, `?6` current session token digest.
pub const RETIRE_BROWSER_SESSION: &str = "UPDATE browser_sessions SET retired_at = ?5 \
WHERE app = ?1 AND token_digest = ?6 AND retired_at IS NULL \
AND EXISTS (SELECT 1 FROM passwordless_challenges AS c \
WHERE c.app = ?1 AND c.purpose = ?2 AND c.identifier = ?3 AND c.claim_digest = ?4)";

/// Creates the pending session of a browser that asks for a code; its token
/// goes into an `HttpOnly` cookie. `?1` app, `?2` principal, `?3` token
/// digest, `?4` CSRF state, `?5` authorized (0 or 1), `?6` expires at.
pub const INSERT_BROWSER_SESSION: &str = "INSERT INTO browser_sessions \
(app, principal, token_digest, csrf_state, authorized, expires_at) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

/// Finds a signed-in session: pending sessions do not match. `?1` app,
/// `?2` token digest, `?3` now. Returns `id`, `principal`, `csrf_state`,
/// `expires_at`.
pub const SELECT_SIGNED_IN_SESSION: &str = "SELECT id, principal, csrf_state, expires_at \
FROM browser_sessions WHERE app = ?1 AND token_digest = ?2 AND authorized = 1 \
AND authenticated_at IS NOT NULL AND retired_at IS NULL AND expires_at > ?3";

/// The session values of one redemption. The host makes the new token and
/// CSRF state from 32 random bytes each and keeps only the token's SHA-256
/// digest; it returns the new token to the browser only after the batch
/// commits and step 1 returned a row.
pub struct SessionRotation<'a> {
    /// SHA-256 digest of the token in the browser's current session cookie.
    pub current_token_digest: &'a [u8; 32],
    /// SHA-256 digest of the new session token.
    pub new_token_digest: &'a [u8; 32],
    /// The new session's CSRF state.
    pub new_csrf_state: &'a [u8; 32],
    /// The host's wanted expiry of the new session, in Unix seconds.
    pub requested_expires_at: i64,
}

/// The two statements of one issue, for one D1 `batch` or one transaction:
/// [`SUPERSEDE_CHALLENGES`] then [`INSERT_CHALLENGE`]. `now` is the value
/// given to [`crate::issue`].
pub fn issue(record: &ChallengeRecord, now: i64) -> [Statement<'_>; 2] {
    [
        Statement::new(
            SUPERSEDE_CHALLENGES,
            vec![
                Value::Text(record.app()),
                Value::Text(record.purpose()),
                Value::Text(record.principal()),
                Value::Integer(now),
            ],
        ),
        Statement::new(
            INSERT_CHALLENGE,
            vec![
                Value::Text(record.app()),
                Value::Text(record.purpose()),
                Value::Text(record.identifier()),
                Value::Text(record.principal()),
                Value::Blob(record.code_digest()),
                Value::Blob(record.link_digest()),
                Value::Integer(record.expires_at()),
                Value::Integer(i64::from(record.attempt_limit())),
            ],
        ),
    ]
}

/// [`SELECT_CHALLENGE`] with its parameters.
pub fn select_challenge<'a>(app: &'a str, purpose: &'a str, identifier: &'a str) -> Statement<'a> {
    Statement::new(
        SELECT_CHALLENGE,
        vec![
            Value::Text(app),
            Value::Text(purpose),
            Value::Text(identifier),
        ],
    )
}

/// [`RECORD_WRONG_ATTEMPT`] for a [`crate::Transition::Invalid`]:
/// `expected_revision` from it, `now` as given to [`crate::evaluate`].
pub fn record_wrong_attempt(
    record: &ChallengeRecord,
    expected_revision: u64,
    now: i64,
) -> Statement<'_> {
    Statement::new(
        RECORD_WRONG_ATTEMPT,
        vec![
            Value::Text(record.app()),
            Value::Text(record.purpose()),
            Value::Text(record.identifier()),
            Value::Integer(revision(expected_revision)),
            Value::Integer(now),
        ],
    )
}

/// The four statements of one redemption, for ONE D1 `batch` (or one SQLite
/// transaction), in this order: [`CONSUME_CHALLENGE`],
/// [`INSERT_SIGNED_IN_SESSION`], [`INSERT_AUTHENTICATION_CAUSE`],
/// [`RETIRE_BROWSER_SESSION`].
///
/// Only a [`ConsumeProposal`] from [`crate::evaluate`] can build it. The
/// redemption succeeded only if the batch committed and step 1 returned one
/// row; otherwise steps 2 to 4 changed nothing.
pub fn redeem<'a>(
    record: &'a ChallengeRecord,
    proposal: &ConsumeProposal,
    session: &SessionRotation<'a>,
) -> [Statement<'a>; 4] {
    let app = Value::Text(record.app());
    let purpose = Value::Text(record.purpose());
    let identifier = Value::Text(record.identifier());
    let now = Value::Integer(proposal.consumed_at());
    let claim = Value::Blob(session.new_token_digest);
    let current = Value::Blob(session.current_token_digest);
    [
        Statement::new(
            CONSUME_CHALLENGE,
            vec![
                app,
                purpose,
                identifier,
                Value::Integer(revision(proposal.expected_revision())),
                now,
                claim,
                current,
            ],
        ),
        Statement::new(
            INSERT_SIGNED_IN_SESSION,
            vec![
                app,
                purpose,
                identifier,
                claim,
                Value::Blob(session.new_csrf_state),
                Value::Integer(session.requested_expires_at),
                now,
                current,
            ],
        ),
        Statement::new(
            INSERT_AUTHENTICATION_CAUSE,
            vec![app, purpose, identifier, claim],
        ),
        Statement::new(
            RETIRE_BROWSER_SESSION,
            vec![app, purpose, identifier, claim, now, current],
        ),
    ]
}

/// [`INSERT_BROWSER_SESSION`] with its parameters.
pub fn insert_browser_session<'a>(
    app: &'a str,
    principal: &'a str,
    token_digest: &'a [u8; 32],
    csrf_state: &'a [u8; 32],
    authorized: bool,
    expires_at: i64,
) -> Statement<'a> {
    Statement::new(
        INSERT_BROWSER_SESSION,
        vec![
            Value::Text(app),
            Value::Text(principal),
            Value::Blob(token_digest),
            Value::Blob(csrf_state),
            Value::Integer(i64::from(authorized)),
            Value::Integer(expires_at),
        ],
    )
}

/// [`SELECT_SIGNED_IN_SESSION`] with its parameters.
pub fn select_signed_in_session<'a>(
    app: &'a str,
    token_digest: &'a [u8; 32],
    now: i64,
) -> Statement<'a> {
    Statement::new(
        SELECT_SIGNED_IN_SESSION,
        vec![
            Value::Text(app),
            Value::Blob(token_digest),
            Value::Integer(now),
        ],
    )
}
