//! Pure proof comparison on a reserved attempt.

use crate::keys::{digest_matches, proof_digest};
use crate::random::TOKEN_HEX;
use crate::reservation::Proof;
use crate::{ChallengeKeys, Reservation};

/// A successful comparison. This is not an authenticated identity,
/// authorization, session, or reusable grant: it only builds the one atomic
/// redeem batch ([`crate::sql::redeem`]).
pub struct ConsumeProposal {
    pub(crate) app: String,
    pub(crate) purpose: String,
    pub(crate) identifier: String,
    pub(crate) principal: String,
    pub(crate) consumed_at: i64,
}

impl ConsumeProposal {
    /// The challenge id to consume.
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The principal that the new session will be for.
    pub fn principal(&self) -> &str {
        &self.principal
    }

    /// The consume time to write: the `now` given to [`evaluate`].
    pub fn consumed_at(&self) -> i64 {
        self.consumed_at
    }
}

/// The result of one comparison.
pub enum Verdict {
    /// The proof is right; run [`crate::sql::redeem`] as one batch.
    Proven(ConsumeProposal),
    /// Refused. There is one refusal for every cause (wrong proof, malformed
    /// proof, expiry), so a reply built from it reveals nothing.
    Refused,
}

/// Compares the proof of one reserved attempt, in constant time, and
/// consumes the reservation: each reservation allows one comparison.
///
/// The slot is already counted, so a wrong proof needs no write. `now` must
/// be read after the reservation returned; at or after the expiry the proof
/// is refused without a comparison.
pub fn evaluate(keys: &ChallengeKeys, reservation: Reservation<'_>, now: i64) -> Verdict {
    if now >= reservation.expires_at {
        return Verdict::Refused;
    }
    let (key, secret) = match reservation.proof {
        Proof::Code(presented) => (&keys.code, normalize_code(presented)),
        Proof::Link(presented) => (&keys.link, normalize_link(presented)),
    };
    let matches = secret.is_some_and(|secret| {
        digest_matches(
            &reservation.digest,
            &proof_digest(
                key,
                reservation.app,
                reservation.purpose,
                &reservation.principal,
                &reservation.identifier,
                secret.as_bytes(),
            ),
        )
    });
    if !matches {
        return Verdict::Refused;
    }
    Verdict::Proven(ConsumeProposal {
        app: reservation.app.to_owned(),
        purpose: reservation.purpose.to_owned(),
        identifier: reservation.identifier,
        principal: reservation.principal,
        consumed_at: now,
    })
}

fn normalize_code(value: &str) -> Option<&str> {
    let value = value.trim();
    (value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_digit())).then_some(value)
}

fn normalize_link(value: &str) -> Option<&str> {
    (value.len() == TOKEN_HEX
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then_some(value)
}
