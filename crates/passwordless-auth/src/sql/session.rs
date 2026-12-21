//! Statements for the signed-in session: the check and the sign-out.

use super::{Statement, Value};

/// Finds a signed-in session. `?1` app, `?2` token digest, `?3` now.
/// Returns `id`, `principal`, `csrf_state`, `expires_at`; compare the CSRF
/// state with [`crate::csrf_matches`]. A retired session is not found.
pub const SELECT_SIGNED_IN_SESSION: &str = "SELECT id, principal, csrf_state, expires_at \
FROM browser_sessions WHERE app = ?1 AND token_digest = ?2 AND authorized = 1 \
AND authenticated_at IS NOT NULL AND retired_at IS NULL AND expires_at > ?3";

/// Sign-out: retires one session, at the time of the database. The row
/// stays (its authentication cause refers to it) until [`super::prune`]
/// deletes both, in the order that the foreign key needs. Never `DELETE` a
/// session: the foreign key refuses it. `?1` app, `?2` token digest.
pub const RETIRE_SESSION: &str = concat!(
    "UPDATE browser_sessions SET retired_at = ",
    db_now!(),
    " WHERE app = ?1 AND token_digest = ?2 AND retired_at IS NULL"
);

/// "Sign out everywhere", step 1: retires every live session of one
/// principal, at the time of the database. `?1` app, `?2` principal.
pub const RETIRE_PRINCIPAL_SESSIONS: &str = concat!(
    "UPDATE browser_sessions SET retired_at = ",
    db_now!(),
    " WHERE app = ?1 AND principal = ?2 AND retired_at IS NULL"
);

/// "Sign out everywhere", step 2 (review 10, finding L1): consumes every
/// open challenge of the principal, at the time of the database, so a code
/// or link that is still in a mailbox (or a stolen one) cannot sign in
/// again. A redeem batch that commits before this batch made a session that
/// step 1 retires; one that runs after it loses its claim
/// (`consumed_at IS NULL` fails). `?1` app, `?2` principal.
pub const CONSUME_PRINCIPAL_CHALLENGES: &str = concat!(
    "UPDATE passwordless_challenges SET consumed_at = ",
    db_now!(),
    ", revision = revision + 1 WHERE app = ?1 AND principal = ?2 AND consumed_at IS NULL"
);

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

/// [`RETIRE_SESSION`] for the session whose token has `token_digest`
/// ([`crate::session_digest`] of the cookie). Run it as one statement, then
/// clear the cookie; one changed row means that the session was live.
pub fn retire_session<'a>(app: &'a str, token_digest: &'a [u8; 32]) -> Statement<'a> {
    Statement::new(
        RETIRE_SESSION,
        vec![Value::Text(app), Value::Blob(token_digest)],
    )
}

/// "Sign out everywhere" for `principal`, as ONE D1 `batch` (or one
/// transaction): [`RETIRE_PRINCIPAL_SESSIONS`], then
/// [`CONSUME_PRINCIPAL_CHALLENGES`]. Take `principal` from the signed-in
/// session that asks (after its CSRF check), never from a form field.
pub fn retire_principal_sessions<'a>(app: &'a str, principal: &'a str) -> [Statement<'a>; 2] {
    let params = || vec![Value::Text(app), Value::Text(principal)];
    [
        Statement::new(RETIRE_PRINCIPAL_SESSIONS, params()),
        Statement::new(CONSUME_PRINCIPAL_CHALLENGES, params()),
    ]
}
