//! Pure proof evaluation and the transitions it proposes.

use crate::keys::{digest_matches, proof_digest};
use crate::random::TOKEN_HEX;
use crate::{ChallengeKeys, ChallengeRecord};

/// A proof presented to the common challenge row.
#[derive(Clone, Copy)]
pub enum Proof<'a> {
    /// The six-digit code as typed. Surrounding whitespace is ignored; any
    /// other form is a wrong proof.
    Code(&'a str),
    /// The link token: exactly 64 lowercase hexadecimal characters.
    Link(&'a str),
}

/// Why no durable mutation may authorize this evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The row belongs to another app, purpose or challenge id.
    ScopeMismatch,
    /// The challenge was already consumed; a proof works once only.
    Consumed,
    /// `now` is at or after the stored expiry.
    Expired,
    /// The failed-attempt limit is reached (or the revision counter is full).
    /// Even a correct proof is refused.
    AttemptsExhausted,
}

/// A successful comparison proposal. This is not an authenticated identity,
/// authorization, session, or reusable grant. A host may use it only as the
/// expected values of one atomic durable consume-and-rotate transaction.
pub struct ConsumeProposal {
    expected_revision: u64,
    next_revision: u64,
    consumed_at: i64,
}

impl ConsumeProposal {
    /// The revision the row must still have when the host consumes it.
    pub fn expected_revision(&self) -> u64 {
        self.expected_revision
    }

    /// The revision to write when the consume succeeds.
    pub fn next_revision(&self) -> u64 {
        self.next_revision
    }

    /// The consume time to write: the `now` given to [`evaluate`].
    pub fn consumed_at(&self) -> i64 {
        self.consumed_at
    }
}

/// The result of pure proof evaluation.
pub enum Transition {
    /// A wrong or malformed proof consumes one attempt and revision if its CAS
    /// predicates still match when durably applied.
    Invalid {
        /// The revision the row must still have.
        expected_revision: u64,
        /// The revision to write.
        next_revision: u64,
        /// The failed-attempt count to write.
        next_attempts: u32,
    },
    /// A comparison succeeded; authorization still requires the host transaction.
    Proven(ConsumeProposal),
    /// No mutation is proposed.
    Refused(Refusal),
}

/// Purely evaluates a proof against one exact app/purpose/identifier row.
///
/// Checks run in this order: scope, consumed, expiry (`now >= expires_at`),
/// attempt limit, then the proof. The digest comparison is constant-time. The
/// result is only a proposal: the host must apply it as one atomic
/// compare-and-swap on the revision, or it proves nothing.
pub fn evaluate(
    keys: &ChallengeKeys,
    record: &ChallengeRecord,
    app: &str,
    purpose: &str,
    identifier: &str,
    proof: Proof<'_>,
    now: i64,
) -> Transition {
    if record.app != app || record.purpose != purpose || record.identifier != identifier {
        return Transition::Refused(Refusal::ScopeMismatch);
    }
    if record.consumed_at.is_some() {
        return Transition::Refused(Refusal::Consumed);
    }
    if now >= record.expires_at {
        return Transition::Refused(Refusal::Expired);
    }
    if record.attempts >= record.attempt_limit {
        return Transition::Refused(Refusal::AttemptsExhausted);
    }
    let matches = match proof {
        Proof::Code(presented) => normalize_code(presented).is_some_and(|code| {
            digest_matches(
                &record.code_digest,
                &proof_digest(
                    &keys.code,
                    &record.app,
                    &record.purpose,
                    &record.principal,
                    &record.identifier,
                    code.as_bytes(),
                ),
            )
        }),
        Proof::Link(presented) => normalize_link(presented).is_some_and(|link| {
            digest_matches(
                &record.link_digest,
                &proof_digest(
                    &keys.link,
                    &record.app,
                    &record.purpose,
                    &record.principal,
                    &record.identifier,
                    link.as_bytes(),
                ),
            )
        }),
    };
    let Some(next_revision) = record.revision.checked_add(1) else {
        return Transition::Refused(Refusal::AttemptsExhausted);
    };
    if matches {
        Transition::Proven(ConsumeProposal {
            expected_revision: record.revision,
            next_revision,
            consumed_at: now,
        })
    } else {
        Transition::Invalid {
            expected_revision: record.revision,
            next_revision,
            next_attempts: record.attempts + 1,
        }
    }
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
