//! The reservation statements: count one attempt before any comparison.

use super::LinkConfirmation;
use super::{Statement, Value};
use crate::random::generate_marker;
use crate::reservation::{Expected, Proof};
use crate::{Error, Reservation, ReservedRow};

/// Reserves one attempt for a code, from the browser that asked: the row is
/// found by the pending-session digest, so another browser finds nothing
/// and nothing is compared. It counts the attempt before the comparison, in
/// one statement, so parallel requests each need their own slot.
/// `?1` app, `?2` purpose, `?3` pending-session digest, `?4` now,
/// `?5` reservation marker. No row: refuse.
pub const RESERVE_CODE_ATTEMPT: &str = "UPDATE passwordless_challenges \
SET attempts = attempts + 1, revision = revision + 1, reservation = ?5 \
WHERE app = ?1 AND purpose = ?2 AND session_digest = ?3 \
AND consumed_at IS NULL AND expires_at > ?4 AND attempts < attempt_limit \
RETURNING identifier, principal, code_digest AS digest, expires_at, attempts, \
attempt_limit, reservation";

/// Reserves one attempt for a link, after the confirm page showed the
/// principal, only with the nonce of the newest confirm page, which it
/// clears (see [`reserve_link`]). It counts `link_attempts`, never the
/// code's `attempts`: someone who has only the challenge id cannot use up
/// the code of the browser that asked. `?1` app, `?2` purpose, `?3` identifier,
/// `?4` the principal that the confirm page showed, `?5` now,
/// `?6` reservation marker, `?7` confirm nonce digest. No row: refuse.
pub const RESERVE_LINK_ATTEMPT: &str = "UPDATE passwordless_challenges \
SET link_attempts = link_attempts + 1, revision = revision + 1, reservation = ?6, \
confirm_digest = NULL \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND principal = ?4 AND confirm_digest = ?7 \
AND consumed_at IS NULL AND expires_at > ?5 AND link_attempts < link_attempt_limit \
RETURNING identifier, principal, link_digest AS digest, expires_at, \
link_attempts AS attempts, link_attempt_limit AS attempt_limit, reservation";

/// One reservation: the statement to run, and what its row must be.
///
/// Run [`Self::statement`] as ONE statement (D1 `run` or `first`). No row:
/// refuse, and compare nothing. One row: pass it to [`Self::reserved`],
/// then to [`crate::evaluate`]. The slot is spent even when the proof is
/// right and the redemption later fails: every presented proof counts.
pub struct Reserve<'a> {
    statement: Statement<'a>,
    expected: Expected<'a>,
}

impl<'a> Reserve<'a> {
    /// The guarded `UPDATE … RETURNING` that counts the attempt.
    pub fn statement(&self) -> &Statement<'a> {
        &self.statement
    }

    /// Accepts the row that [`Self::statement`] returned. A row that this
    /// reservation did not write (for example a plain `SELECT`), or an
    /// inconsistent one, is refused with [`Error::InvalidScope`].
    ///
    /// The marker is a random 53-bit value that the statement binds, so the
    /// host can see it in [`Statement::params`]. It guards against honest
    /// mistakes ("UPDATE, then SELECT", a parallel or failed reservation),
    /// not against a host that copies it into a forged row on purpose.
    pub fn reserved(self, row: ReservedRow) -> Result<Reservation<'a>, Error> {
        self.expected.accept(row).ok_or(Error::InvalidScope)
    }

    /// The marker that the statement writes; the unit tests forge rows with it.
    #[cfg(test)]
    pub(crate) fn marker(&self) -> i64 {
        self.expected.marker
    }
}

/// [`RESERVE_CODE_ATTEMPT`] for the code that a browser typed.
/// `pending_digest` is [`crate::session_digest`] of the browser's pending
/// cookie. The code works only from the browser that asked; a browser
/// without that cookie cannot reserve, so its proof is never compared.
pub fn reserve_code<'a>(
    app: &'a str,
    purpose: &'a str,
    pending_digest: &'a [u8; 32],
    code: &'a str,
    now: i64,
) -> Result<Reserve<'a>, Error> {
    crate::issue::validate_now(now)?;
    let marker = generate_marker()?;
    Ok(Reserve {
        statement: Statement::new(
            RESERVE_CODE_ATTEMPT,
            vec![
                Value::Text(app),
                Value::Text(purpose),
                Value::Blob(pending_digest),
                Value::Integer(now),
                Value::Integer(marker),
            ],
        ),
        expected: Expected {
            app,
            purpose,
            proof: Proof::Code(code),
            identifier: None,
            principal: None,
            marker,
        },
    })
}

/// [`RESERVE_LINK_ATTEMPT`] for a link, in any browser, but only after the
/// confirm step: the host showed the principal on the page of
/// [`super::open_confirm`], and the user pressed its button (a `POST` that
/// carries the link, the principal and the nonce back, see
/// [`LinkConfirmation`]). A principal that does not match the challenge,
/// or a nonce that is not the one of the newest confirm page of this
/// browser, reserves nothing and counts no attempt.
pub fn reserve_link<'a>(
    app: &'a str,
    purpose: &'a str,
    confirmation: &'a LinkConfirmation,
    now: i64,
) -> Result<Reserve<'a>, Error> {
    crate::issue::validate_now(now)?;
    let marker = generate_marker()?;
    let nonce = confirmation
        .confirm_digest
        .as_ref()
        .map_or(Value::Null, |digest| Value::Blob(digest));
    Ok(Reserve {
        statement: Statement::new(
            RESERVE_LINK_ATTEMPT,
            vec![
                Value::Text(app),
                Value::Text(purpose),
                Value::Text(&confirmation.identifier),
                Value::Text(&confirmation.shown_principal),
                Value::Integer(now),
                Value::Integer(marker),
                nonce,
            ],
        ),
        expected: Expected {
            app,
            purpose,
            proof: Proof::Link(&confirmation.token),
            identifier: Some(&confirmation.identifier),
            principal: Some(&confirmation.shown_principal),
            marker,
        },
    })
}
