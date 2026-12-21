//! Statements for the challenge life cycle and the signed-in session.

use super::sends::{SendSubject, record_send};
use super::{Statement, Value};
use crate::{ChallengeRecord, ConsumeProposal};

/// Issue, step 2: retires the challenge of the browser's previous pending
/// session (the browser asks again), only if step 1 recorded the send.
/// Another browser's challenge is never touched, so asking for an address
/// cannot cancel the code that its owner is typing. `?1` app,
/// `?2` previous pending-session digest (`NULL`: none), `?3` now,
/// `?4` the new identifier.
pub const SUPERSEDE_CHALLENGES: &str = "UPDATE passwordless_challenges \
SET consumed_at = ?3, revision = revision + 1 \
WHERE app = ?1 AND session_digest = ?2 AND consumed_at IS NULL \
AND EXISTS (SELECT 1 FROM passwordless_sends WHERE app = ?1 AND challenge_id = ?4)";

/// Issue, step 3: inserts the new challenge, only if step 1 recorded the
/// send. `?1` app, `?2` purpose, `?3` identifier, `?4` principal,
/// `?5` code digest, `?6` link digest, `?7` pending-session digest,
/// `?8` expires at, `?9` attempt limit (for the code, and separately for
/// the link).
pub const INSERT_CHALLENGE: &str = "INSERT INTO passwordless_challenges \
(app, purpose, identifier, principal, revision, code_digest, link_digest, \
session_digest, expires_at, attempts, attempt_limit, link_attempts, link_attempt_limit, \
consumed_at, claim_digest, reservation) \
SELECT ?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, 0, ?9, 0, ?9, NULL, NULL, NULL \
WHERE EXISTS (SELECT 1 FROM passwordless_sends WHERE app = ?1 AND challenge_id = ?3)";

/// The confirm page of a link: the principal to show, while the challenge
/// can still be used. It reads no digest and compares nothing.
/// `?1` app, `?2` purpose, `?3` identifier, `?4` now. Returns `principal`.
pub const SELECT_LINK_TARGET: &str = "SELECT principal FROM passwordless_challenges \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND consumed_at IS NULL \
AND expires_at > ?4 AND link_attempts < link_attempt_limit";

/// Redeem, step 1: the claim. Consumes the challenge only if it is still
/// unconsumed and unexpired **at the time of the database when the batch
/// runs**, so a batch that waited (a retry, a queue) after
/// [`crate::evaluate`] cannot sign in after the expiry. The attempt was
/// counted by the reservation, so no revision is compared: a right proof is
/// not lost to a parallel guess. `?1` app, `?2` purpose, `?3` identifier,
/// `?4` new session token digest. Returns `principal` and `expires_at`; one
/// row means success.
pub const CONSUME_CHALLENGE: &str = concat!(
    "UPDATE passwordless_challenges SET consumed_at = ",
    db_now!(),
    ", revision = revision + 1, claim_digest = ?4 \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND consumed_at IS NULL \
AND expires_at > ",
    db_now!(),
    " RETURNING principal, expires_at"
);

/// Redeem, step 2: inserts the signed-in session, only for the claim of
/// step 1. Its expiry is the host's requested expiry: the pending session
/// does not limit it. `?1` app, `?2` purpose, `?3` identifier, `?4` new
/// session token digest, `?5` new CSRF state, `?6` requested expiry.
/// Returns `id` and `expires_at`.
pub const INSERT_SIGNED_IN_SESSION: &str = concat!(
    "INSERT INTO browser_sessions \
(app, principal, token_digest, csrf_state, authorized, expires_at, authenticated_at) \
SELECT c.app, c.principal, c.claim_digest, ?5, 1, ?6, ",
    db_now!(),
    " FROM passwordless_challenges AS c \
WHERE c.app = ?1 AND c.purpose = ?2 AND c.identifier = ?3 AND c.claim_digest = ?4 \
RETURNING id, expires_at"
);

/// Redeem, step 3: records the challenge as the cause of the new session.
/// The primary key allows one session per challenge; a second insert fails
/// the whole batch. `?1` app, `?2` purpose, `?3` identifier, `?4` new session
/// token digest.
pub const INSERT_AUTHENTICATION_CAUSE: &str = "INSERT INTO authentication_causes \
(app, challenge_id, session_id) \
SELECT c.app, c.identifier, s.id FROM passwordless_challenges AS c \
JOIN browser_sessions AS s ON s.app = c.app AND s.token_digest = c.claim_digest \
WHERE c.app = ?1 AND c.purpose = ?2 AND c.identifier = ?3 AND c.claim_digest = ?4";

/// The new session of one redemption. The host makes the token and CSRF
/// state from 32 random bytes each and keeps only the token's SHA-256
/// digest; it returns the token to the browser only after the batch commits
/// and step 1 returned a row.
pub struct SessionRotation<'a> {
    /// SHA-256 digest of the new session token.
    pub new_token_digest: &'a [u8; 32],
    /// The new session's CSRF state.
    pub new_csrf_state: &'a [u8; 32],
    /// The host's wanted expiry of the new session, in Unix seconds.
    pub requested_expires_at: i64,
}

/// The three statements of one issue, for ONE D1 `batch` or one
/// transaction: [`super::RECORD_SEND`], [`SUPERSEDE_CHALLENGES`],
/// [`INSERT_CHALLENGE`]. The send limit is part of the issue: steps 2 and 3
/// do nothing unless step 1 wrote its row. Pass the changed-row count of
/// step 1 to [`crate::SendLimits::decide`]; send the email only on
/// [`crate::SendDecision::Send`], and set the pending cookie only then.
///
/// `previous_pending` is [`crate::session_digest`] of the pending cookie
/// that the browser already holds, if any; its challenge stops working.
pub fn issue<'a>(
    record: &'a ChallengeRecord,
    send: &SendSubject<'a>,
    previous_pending: Option<&'a [u8; 32]>,
    now: i64,
) -> [Statement<'a>; 3] {
    let app = Value::Text(record.app());
    let identifier = Value::Text(record.identifier());
    [
        record_send(record.app(), send, record.identifier(), now),
        Statement::new(
            SUPERSEDE_CHALLENGES,
            vec![
                app,
                previous_pending.map_or(Value::Null, |digest| Value::Blob(digest)),
                Value::Integer(now),
                identifier,
            ],
        ),
        Statement::new(
            INSERT_CHALLENGE,
            vec![
                app,
                Value::Text(record.purpose()),
                identifier,
                Value::Text(record.principal()),
                Value::Blob(record.code_digest()),
                Value::Blob(record.link_digest()),
                Value::Blob(record.session_digest()),
                Value::Integer(record.expires_at()),
                Value::Integer(i64::from(record.attempt_limit())),
            ],
        ),
    ]
}

/// [`SELECT_LINK_TARGET`] with its parameters.
pub fn select_link_target<'a>(
    app: &'a str,
    purpose: &'a str,
    identifier: &'a str,
    now: i64,
) -> Statement<'a> {
    Statement::new(
        SELECT_LINK_TARGET,
        vec![
            Value::Text(app),
            Value::Text(purpose),
            Value::Text(identifier),
            Value::Integer(now),
        ],
    )
}

/// One redemption: it owns the [`ConsumeProposal`], so a proposal builds
/// one batch only. Deliberately without `Debug` and `Clone`.
pub struct Redeem<'a> {
    proposal: ConsumeProposal,
    session: &'a SessionRotation<'a>,
}

impl Redeem<'_> {
    /// The three statements, for ONE D1 `batch` (or one SQLite
    /// transaction), in this order: [`CONSUME_CHALLENGE`],
    /// [`INSERT_SIGNED_IN_SESSION`], [`INSERT_AUTHENTICATION_CAUSE`].
    /// Running the same batch again finds the challenge consumed and fails
    /// or changes nothing.
    pub fn statements(&self) -> [Statement<'_>; 3] {
        let proposal = &self.proposal;
        let app = Value::Text(&proposal.app);
        let purpose = Value::Text(&proposal.purpose);
        let identifier = Value::Text(&proposal.identifier);
        let claim = Value::Blob(self.session.new_token_digest);
        [
            Statement::new(CONSUME_CHALLENGE, vec![app, purpose, identifier, claim]),
            Statement::new(
                INSERT_SIGNED_IN_SESSION,
                vec![
                    app,
                    purpose,
                    identifier,
                    claim,
                    Value::Blob(self.session.new_csrf_state),
                    Value::Integer(self.session.requested_expires_at),
                ],
            ),
            Statement::new(
                INSERT_AUTHENTICATION_CAUSE,
                vec![app, purpose, identifier, claim],
            ),
        ]
    }
}

/// The redemption of one proven proposal; run [`Redeem::statements`] as
/// ONE D1 `batch`, as soon as [`crate::evaluate`] returned.
///
/// Only a [`ConsumeProposal`] from [`crate::evaluate`] can build it, and
/// this function takes it by value: one proposal, one redemption. The claim
/// checks the expiry with the time of the database when the batch runs.
/// The redemption succeeded only if the batch committed and step 1 returned
/// one row; otherwise steps 2 and 3 changed nothing. Give the same refusal
/// as for a wrong proof: a claim fails only when the challenge is already
/// consumed or expired, so the refusal reveals nothing that can be used.
///
/// A proposal cannot be used twice:
///
/// ```compile_fail
/// use passwordless_auth::ConsumeProposal;
/// use passwordless_auth::sql::{self, SessionRotation};
/// fn twice(proposal: ConsumeProposal, rotation: &SessionRotation<'_>) {
///     let first = sql::redeem(proposal, rotation);
///     let second = sql::redeem(proposal, rotation); // E0382: moved value
/// }
/// ```
///
/// ```
/// use passwordless_auth::ConsumeProposal;
/// use passwordless_auth::sql::{self, SessionRotation};
/// fn once(proposal: ConsumeProposal, rotation: &SessionRotation<'_>) -> usize {
///     sql::redeem(proposal, rotation).statements().len()
/// }
/// ```
pub fn redeem<'a>(proposal: ConsumeProposal, session: &'a SessionRotation<'a>) -> Redeem<'a> {
    Redeem { proposal, session }
}
