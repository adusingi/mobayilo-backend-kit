//! Operator statements: list the purchases whose credit is held, release
//! a hold after an operator checked the charge in Stripe (R-L2), and close
//! a dispute that no readable event closed (P-L3).

use super::plan::{Batch, settle};
use crate::Error;
use crate::purchase::valid_time;
use stripe_protocol::sql::Statement;
use stripe_protocol::{DisputeStatus, identifier};

/// Purchases whose credit is held because a refund or dispute object of
/// their PaymentIntent had a shape this crate cannot read (`unsupported`).
/// The customer paid, and the view grants 0 units until an operator
/// releases the hold with [`release_charge_hold`]. No parameter. Returns
/// `purchase_id`, `payment_id`, `target_id`, `credit_units`,
/// `granted_units`, `charge_updated_at`, and `open_disputes` (a release
/// is refused while it is above 0).
pub const SELECT_HELD_PURCHASES: &str = "SELECT p.purchase_id, p.payment_id, p.target_id, \
p.credit_units, p.granted_units, c.updated_at AS charge_updated_at, \
(SELECT count(*) FROM topup_disputes AS d WHERE d.payment_id = p.payment_id \
AND d.status = 'open') AS open_disputes \
FROM topup_purchases AS p JOIN topup_charges AS c ON c.payment_id = p.payment_id \
WHERE c.unsupported <> 0 ORDER BY c.updated_at, p.purchase_id";

/// Releases the hold of one PaymentIntent with the charge facts that the
/// operator read in the Stripe dashboard: the currency, the captured
/// amount and the total refunded so far. The refunded amount never goes
/// down. Only a held row changes, and only while no dispute of the
/// payment is open (P-L3: wait for the dispute, or close it with
/// [`resolve_dispute`]). `?1` payment id, `?2` currency, `?3` charged
/// amount, `?4` refunded amount, `?5` now. Returns `payment_id` when it
/// released; no row means refused or nothing to release.
pub const RELEASE_CHARGE_HOLD: &str = "UPDATE topup_charges SET unsupported = 0, \
currency = ?2, charged_minor = ?3, \
refunded_minor = CASE WHEN refunded_minor > ?4 THEN refunded_minor ELSE ?4 END, \
updated_at = ?5 WHERE payment_id = ?1 AND unsupported <> 0 \
AND NOT EXISTS (SELECT 1 FROM topup_disputes AS d WHERE d.payment_id = ?1 \
AND d.status = 'open') RETURNING payment_id";

/// Closes an open dispute with the state that the operator read in the
/// Stripe dashboard, for a dispute that no readable event closed. A closed
/// dispute does not change. The close is marked `operator_closed`: a later
/// readable Stripe event still sets Stripe's status (F5). `?1` dispute id,
/// `?2` payment id, `?3` status (`won`, `lost` or `inquiry_closed`), `?4`
/// now. Returns `dispute_id` when it closed one.
pub const RESOLVE_DISPUTE: &str = "UPDATE topup_disputes SET status = ?3, updated_at = ?4, \
operator_closed = 1 WHERE dispute_id = ?1 AND payment_id = ?2 AND status = 'open' \
RETURNING dispute_id";

/// The operator's reading of one charge in the Stripe dashboard.
#[derive(Clone, Copy, Debug)]
pub struct ChargeReview<'a> {
    /// The PaymentIntent (`pi_...`) of the held purchase.
    pub payment_id: &'a str,
    /// Lowercase ISO 4217 currency of the charge.
    pub currency: &'a str,
    /// The captured amount, in minor units.
    pub charged_minor: i64,
    /// The total refunded so far, 0 to `charged_minor`.
    pub refunded_minor: i64,
    /// An id of the operator's decision (for example a ticket id); the
    /// ledger entry names it as its cause.
    pub decision_id: &'a str,
}

/// The batch that releases a hold: [`RELEASE_CHARGE_HOLD`], then the
/// settle statements, in ONE batch. Disputes are not changed: the release
/// is refused while one is open, and a lost dispute still withholds the
/// credit. The first statement returns a row when it released; the last
/// returns the ledger entry, if the release changed the credit.
pub fn release_charge_hold(review: ChargeReview<'_>, now: i64) -> Result<Batch, Error> {
    valid_time(now)?;
    let currency = review.currency;
    if !review.payment_id.starts_with("pi_")
        || !identifier(review.payment_id)
        || !identifier(review.decision_id)
        || currency.len() != 3
        || !currency.bytes().all(|byte| byte.is_ascii_lowercase())
        || !(1..=i64::from(i32::MAX)).contains(&review.charged_minor)
        || !(0..=review.charged_minor).contains(&review.refunded_minor)
    {
        return Err(Error::InvalidInput);
    }
    let cause = format!("operator_{}", review.decision_id);
    let mut statements = vec![Statement::new(
        RELEASE_CHARGE_HOLD,
        vec![
            review.payment_id.into(),
            currency.into(),
            review.charged_minor.into(),
            review.refunded_minor.into(),
            now.into(),
        ],
    )];
    statements.extend(settle(None, Some(review.payment_id), &cause, now));
    Ok(Batch { statements })
}

/// The operator's reading of one dispute in the Stripe dashboard.
#[derive(Clone, Copy, Debug)]
pub struct DisputeReview<'a> {
    /// The PaymentIntent (`pi_...`) of the dispute.
    pub payment_id: &'a str,
    /// The stored dispute id: Stripe's id, or `unknown_<event id>` for a
    /// dispute event without a readable id.
    pub dispute_id: &'a str,
    /// The closed state: `Won`, `Lost` or `InquiryClosed` (`Open` is
    /// refused).
    pub status: DisputeStatus,
    /// An id of the operator's decision; the ledger entry names it.
    pub decision_id: &'a str,
}

/// The batch that closes a dispute: [`RESOLVE_DISPUTE`], then the settle
/// statements, in ONE batch. A won or closed inquiry lets the credit come
/// back (after [`release_charge_hold`] if the charge is held); a lost one
/// keeps it withheld. Stripe's later readable result wins over it.
pub fn resolve_dispute(review: DisputeReview<'_>, now: i64) -> Result<Batch, Error> {
    valid_time(now)?;
    let dispute = review.dispute_id;
    if !review.payment_id.starts_with("pi_")
        || !identifier(review.payment_id)
        || !dispute
            .strip_prefix("unknown_")
            .map_or(identifier(dispute), identifier)
        || !identifier(review.decision_id)
        || review.status == DisputeStatus::Open
    {
        return Err(Error::InvalidInput);
    }
    let cause = format!("operator_{}", review.decision_id);
    let mut statements = vec![Statement::new(
        RESOLVE_DISPUTE,
        vec![
            dispute.into(),
            review.payment_id.into(),
            review.status.as_str().into(),
            now.into(),
        ],
    )];
    statements.extend(settle(None, Some(review.payment_id), &cause, now));
    Ok(Batch { statements })
}
