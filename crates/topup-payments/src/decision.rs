//! Binding of a verified top-up event to a durable purchase.

use crate::purchase::validate_record;
use crate::{Error, PurchaseRecord, PurchaseState};
use stripe_protocol::{SessionState, TopupFact, VerifiedTopupEvent};

#[derive(Clone, Debug, PartialEq, Eq)]
/// The durable receipt of one verified event.
pub struct Receipt {
    /// The event id (or `lookup_<digest>`); unique per receipt.
    pub id: String,
    /// SHA-256 of the raw body. The same id with another digest is a conflict.
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Provider ids that the store must claim uniquely for one purchase.
pub struct EconomicClaim {
    /// The purchase that claims the ids.
    pub purchase_id: String,
    /// The Checkout Session id.
    pub session_id: Option<String>,
    /// The PaymentIntent id. One payment must never serve two purchases.
    pub payment_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Why an event is recorded without a state change.
pub enum RecordReason {
    /// The event belongs to another application or is a type this crate ignores.
    ForeignOrUnrelated,
    /// No purchase row was found for the event.
    UnknownPurchase,
    /// A second paid fact for a purchase that is already paid.
    AlreadyPaid,
    /// The purchase already failed or expired.
    TerminalPurchase,
    /// A late pending, failed or expired fact; a paid purchase never moves back.
    PreservePaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Which verified fact contradicts the stored purchase.
pub enum Mismatch {
    /// `metadata[purchase_id]` differs.
    Purchase,
    /// `client_reference_id` differs.
    Target,
    /// The customer differs.
    Customer,
    /// The amount differs.
    Amount,
    /// The currency differs.
    Currency,
    /// Live mode differs.
    Mode,
    /// The session differs from the one already bound.
    Session,
    /// The PaymentIntent differs from the one already bound.
    Payment,
    /// A paid fact has no PaymentIntent.
    MissingPayment,
}

/// Effect that a durable adapter applies together with receipt and economic
/// claims. Refunds are notices only; the application chooses reversal policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Grant the product once and mark the purchase paid.
    Credit {
        /// The purchase's product code, for the host's grant mapping.
        product_code: String,
    },
    /// Keep or set the pending state and bind the provider ids.
    MarkPending,
    /// Mark the purchase failed.
    MarkFailed,
    /// Mark the purchase expired.
    MarkExpired,
    /// A refund of the purchase's payment. `refunded_minor` is the cumulative
    /// refunded amount; `full` is true when it equals the charge.
    RefundNotice {
        /// Cumulative refunded amount in minor units.
        refunded_minor: i64,
        /// True when the whole charge is refunded.
        full: bool,
    },
    /// Store the receipt only.
    RecordOnly(RecordReason),
    /// Store the receipt only and flag the contradiction; never grant.
    Reject(Mismatch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Everything one event changes, to be applied in one atomic store operation.
pub struct AtomicDecision {
    /// The receipt to insert.
    pub receipt: Receipt,
    /// The provider ids to claim, if the event matched the purchase.
    pub claim: Option<EconomicClaim>,
    /// The state change.
    pub effect: Effect,
}

impl AtomicDecision {
    /// True only for [`Effect::Credit`]: the store must apply a grant.
    pub fn grants_credit(&self) -> bool {
        matches!(self.effect, Effect::Credit { .. })
    }
}

/// Binds verified facts to a durable purchase. It does not deduplicate in
/// process; every returned decision must cross [`AtomicStore::apply_atomic`](crate::AtomicStore::apply_atomic).
pub fn decide(
    purchase: Option<&PurchaseRecord>,
    event: &VerifiedTopupEvent,
) -> Result<AtomicDecision, Error> {
    if let Some(purchase) = purchase {
        validate_record(purchase)?;
    }
    let receipt = Receipt {
        id: event.id().into(),
        digest: event.digest().into(),
    };
    match event.fact() {
        TopupFact::Ignored => Ok(AtomicDecision {
            receipt,
            claim: None,
            effect: Effect::RecordOnly(RecordReason::ForeignOrUnrelated),
        }),
        TopupFact::Session(fact) => {
            let Some(purchase) = purchase else {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::RecordOnly(RecordReason::UnknownPurchase),
                });
            };
            let mismatch = if fact.purchase_id != purchase.purchase_id {
                Some(Mismatch::Purchase)
            } else if fact.target_id != purchase.target_id {
                Some(Mismatch::Target)
            } else if fact.customer_id != purchase.customer_id {
                Some(Mismatch::Customer)
            } else if fact.amount_minor != purchase.amount_minor {
                Some(Mismatch::Amount)
            } else if fact.currency != purchase.currency {
                Some(Mismatch::Currency)
            } else if fact.livemode != purchase.livemode {
                Some(Mismatch::Mode)
            } else if purchase
                .session_id
                .as_deref()
                .is_some_and(|value| value != fact.session_id)
            {
                Some(Mismatch::Session)
            } else if purchase
                .payment_id
                .as_deref()
                .is_some_and(|value| fact.payment_id.as_deref() != Some(value))
            {
                Some(Mismatch::Payment)
            } else if fact.state == SessionState::Paid && fact.payment_id.is_none() {
                Some(Mismatch::MissingPayment)
            } else {
                None
            };
            if let Some(mismatch) = mismatch {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::Reject(mismatch),
                });
            }
            let claim = Some(EconomicClaim {
                purchase_id: purchase.purchase_id.clone(),
                session_id: Some(fact.session_id.clone()),
                payment_id: fact.payment_id.clone(),
            });
            let effect = match (purchase.state, fact.state) {
                (
                    PurchaseState::Paid,
                    SessionState::Pending | SessionState::Failed | SessionState::Expired,
                ) => Effect::RecordOnly(RecordReason::PreservePaid),
                (PurchaseState::Paid, SessionState::Paid) => {
                    Effect::RecordOnly(RecordReason::AlreadyPaid)
                }
                (PurchaseState::Failed | PurchaseState::Expired, _) => {
                    Effect::RecordOnly(RecordReason::TerminalPurchase)
                }
                (_, SessionState::Paid) => Effect::Credit {
                    product_code: purchase.product_code.clone(),
                },
                (_, SessionState::Pending) => Effect::MarkPending,
                (_, SessionState::Failed) => Effect::MarkFailed,
                (_, SessionState::Expired) => Effect::MarkExpired,
            };
            Ok(AtomicDecision {
                receipt,
                claim,
                effect,
            })
        }
        TopupFact::Refund(fact) => {
            let Some(purchase) = purchase else {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::RecordOnly(RecordReason::UnknownPurchase),
                });
            };
            let mismatch = if purchase.payment_id.as_deref() != Some(&fact.payment_id) {
                Some(Mismatch::Payment)
            } else if purchase.amount_minor != fact.charged_minor {
                Some(Mismatch::Amount)
            } else if purchase.currency != fact.currency {
                Some(Mismatch::Currency)
            } else if purchase.livemode != fact.livemode {
                Some(Mismatch::Mode)
            } else {
                None
            };
            if let Some(mismatch) = mismatch {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::Reject(mismatch),
                });
            }
            Ok(AtomicDecision {
                receipt,
                claim: Some(EconomicClaim {
                    purchase_id: purchase.purchase_id.clone(),
                    session_id: purchase.session_id.clone(),
                    payment_id: Some(fact.payment_id.clone()),
                }),
                effect: Effect::RefundNotice {
                    refunded_minor: fact.refunded_minor,
                    full: fact.refunded_minor == fact.charged_minor,
                },
            })
        }
    }
}
