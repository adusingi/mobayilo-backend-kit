//! The atomic persistence seam and the grant check in front of it.

use crate::AtomicDecision;

/// Application persistence seam. Implementations must perform all of the
/// following in one database transaction or equivalent atomic batch:
///
/// - insert the receipt ID and digest, treating same-ID/different-digest as a conflict;
/// - claim session and payment IDs uniquely for the purchase;
/// - transition the purchase without moving a paid purchase backwards; and
/// - apply `grant` at most once for the purchase when the effect is `Credit`.
///
/// A preflight duplicate query followed by a separate credit write does not
/// satisfy this interface.
pub trait AtomicStore<G> {
    /// The store's error.
    type Error;
    /// What the store returns after it applied the decision.
    type Outcome;

    /// Applies the receipt, claims, transition and grant in one transaction (see
    /// the trait rules). Must fail without partial writes.
    fn apply_atomic(
        &mut self,
        decision: &AtomicDecision,
        grant: Option<&G>,
    ) -> Result<Self::Outcome, Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
/// Error of [`apply_atomically`].
pub enum ApplyError<E> {
    /// A grant was given for a decision that is not a credit, or none for a
    /// credit. Nothing was written.
    GrantMismatch,
    /// The store failed.
    Store(E),
}

/// Enforces that application-owned grant data accompanies only credit effects,
/// then crosses the durable adapter seam exactly once.
pub fn apply_atomically<S, G>(
    store: &mut S,
    decision: &AtomicDecision,
    grant: Option<&G>,
) -> Result<S::Outcome, ApplyError<S::Error>>
where
    S: AtomicStore<G>,
{
    if decision.grants_credit() != grant.is_some() {
        return Err(ApplyError::GrantMismatch);
    }
    store
        .apply_atomic(decision, grant)
        .map_err(ApplyError::Store)
}
