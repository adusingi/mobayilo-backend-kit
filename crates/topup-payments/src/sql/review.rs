//! Operator statements: list the purchases whose credit is held, and
//! release a hold after an operator checked the charge in Stripe (R-L2).

use super::plan::{Batch, settle};
use crate::Error;
use crate::purchase::valid_time;
use stripe_protocol::identifier;
use stripe_protocol::sql::Statement;

/// Purchases whose credit is held because a refund or dispute object of
/// their PaymentIntent had a shape this crate cannot read (`unsupported`).
/// The customer paid, and the view grants 0 units until an operator
/// releases the hold with [`release_charge_hold`]. No parameter. Returns
/// `purchase_id`, `payment_id`, `target_id`, `credit_units`,
/// `granted_units`, `charge_updated_at`.
pub const SELECT_HELD_PURCHASES: &str = "SELECT p.purchase_id, p.payment_id, p.target_id, \
p.credit_units, p.granted_units, c.updated_at AS charge_updated_at \
FROM topup_purchases AS p JOIN topup_charges AS c ON c.payment_id = p.payment_id \
WHERE c.unsupported <> 0 ORDER BY c.updated_at, p.purchase_id";

/// Releases the hold of one PaymentIntent with the charge facts that the
/// operator read in the Stripe dashboard: the currency, the captured
/// amount and the total refunded so far. The refunded amount never goes
/// down. Only a held row changes. `?1` payment id, `?2` currency, `?3`
/// charged amount, `?4` refunded amount, `?5` now.
pub const RELEASE_CHARGE_HOLD: &str = "UPDATE topup_charges SET unsupported = 0, \
currency = ?2, charged_minor = ?3, \
refunded_minor = CASE WHEN refunded_minor > ?4 THEN refunded_minor ELSE ?4 END, \
updated_at = ?5 WHERE payment_id = ?1 AND unsupported <> 0";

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
/// settle statements, in ONE batch. Disputes are not changed: an open or
/// lost dispute still withholds the credit. The last statement returns the
/// ledger entry, if the release changed the credit.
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
