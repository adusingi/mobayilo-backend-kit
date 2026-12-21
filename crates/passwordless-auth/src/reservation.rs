//! A reserved attempt: the only input from which a proof is compared.

use crate::ProofDigest;
use crate::issue::validate_scope;
use crate::random::valid_identifier;

/// Which proof a reservation is for. A code reservation compares only the
/// code digest, a link reservation only the link digest.
#[derive(Clone, Copy)]
pub(crate) enum Proof<'a> {
    /// The six-digit code as typed.
    Code(&'a str),
    /// The 64-character link token.
    Link(&'a str),
}

/// The row that a reservation statement returned, as the host's driver
/// reads it (columns `identifier`, `principal`, `digest`, `expires_at`,
/// `attempts`, `attempt_limit`, `reservation`). Deliberately without
/// `Debug`: `digest` is a keyed proof digest.
pub struct ReservedRow {
    /// Column `identifier`.
    pub identifier: String,
    /// Column `principal`.
    pub principal: String,
    /// Column `digest`: the code or link digest, 32 bytes.
    pub digest: Vec<u8>,
    /// Column `expires_at`.
    pub expires_at: i64,
    /// Column `attempts`: the count after this reservation, at least 1.
    pub attempts: i64,
    /// Column `attempt_limit`.
    pub attempt_limit: i64,
    /// Column `reservation`: the marker this reservation wrote.
    pub reservation: i64,
}

/// One reserved attempt slot and the proof it is for. Only
/// [`crate::sql::Reserve::reserved`] makes one, and [`crate::evaluate`]
/// consumes it: one reservation, at most one comparison. Deliberately
/// without `Debug`, `Clone`, or serialization.
pub struct Reservation<'a> {
    pub(crate) app: &'a str,
    pub(crate) purpose: &'a str,
    pub(crate) identifier: String,
    pub(crate) principal: String,
    pub(crate) proof: Proof<'a>,
    pub(crate) digest: ProofDigest,
    pub(crate) expires_at: i64,
}

/// What a reservation expects of its row; the checks of
/// [`crate::sql::Reserve::reserved`].
pub(crate) struct Expected<'a> {
    pub(crate) app: &'a str,
    pub(crate) purpose: &'a str,
    pub(crate) proof: Proof<'a>,
    pub(crate) identifier: Option<&'a str>,
    pub(crate) principal: Option<&'a str>,
    pub(crate) marker: i64,
}

impl<'a> Expected<'a> {
    /// Accepts the row only if it is the row this reservation wrote: same
    /// marker, a consistent count, and the identifier and principal asked for.
    pub(crate) fn accept(self, row: ReservedRow) -> Option<Reservation<'a>> {
        let consistent = row.reservation == self.marker
            && valid_identifier(&row.identifier)
            && validate_scope(&row.principal).is_ok()
            && row.expires_at > 0
            && row.attempts >= 1
            && row.attempts <= row.attempt_limit
            && self.identifier.is_none_or(|id| id == row.identifier)
            && self.principal.is_none_or(|p| p == row.principal);
        if !consistent {
            return None;
        }
        Some(Reservation {
            app: self.app,
            purpose: self.purpose,
            identifier: row.identifier,
            principal: row.principal,
            proof: self.proof,
            digest: row.digest.try_into().ok()?,
            expires_at: row.expires_at,
        })
    }
}
