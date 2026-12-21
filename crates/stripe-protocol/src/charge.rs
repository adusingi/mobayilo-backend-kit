//! Refund, failed-refund and dispute facts, keyed by the PaymentIntent.
//!
//! These objects carry no reliable ownership marker, so they are matched to
//! a purchase by `payment_intent` only, and they are read leniently: an
//! object without a PaymentIntent is not ours (ignored), and an object of a
//! shape this crate does not support becomes [`ChargeChange::Unsupported`]
//! instead of an error. Strict meaning is applied only after the host's own
//! purchase row matched the payment (in the SQL contract).

use crate::checkout::currency;
use crate::json::optional_id;
use crate::{Ignored, Ownership};
use serde_json::Value;

/// The state of a dispute (chargeback or inquiry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisputeStatus {
    /// Open: `needs_response`, `under_review`, the `warning_*` inquiry states
    /// that are not closed, or a status this crate does not know (safe side).
    Open,
    /// `won`: the funds stay with the merchant.
    Won,
    /// `lost`: the funds went back to the customer.
    Lost,
    /// `warning_closed`: an inquiry closed without a chargeback.
    InquiryClosed,
}

impl DisputeStatus {
    /// The stored name: `open`, `won`, `lost` or `inquiry_closed`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Won => "won",
            Self::Lost => "lost",
            Self::InquiryClosed => "inquiry_closed",
        }
    }
}

/// What changed on the charge of one PaymentIntent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChargeChange {
    /// `charge.refunded`: the cumulative refunded amount of a fully captured,
    /// paid charge.
    Refunded {
        /// Lowercase ISO 4217 currency.
        currency: String,
        /// The captured amount, equal to the charge amount.
        charged_minor: i64,
        /// Total refunded so far, 1 to `charged_minor` (not this refund alone).
        refunded_minor: i64,
    },
    /// `refund.failed` (or a refund update with status `failed`): money that
    /// was to go back stays with the merchant. A notice for the operator.
    RefundFailed {
        /// The refund id (`re_...`).
        refund_id: String,
        /// Lowercase ISO 4217 currency.
        currency: String,
        /// The amount of the failed refund.
        amount_minor: i64,
    },
    /// `charge.dispute.*`: a dispute was opened, changed or closed.
    Dispute {
        /// The dispute id (`dp_...` or `du_...`).
        dispute_id: String,
        /// Lowercase ISO 4217 currency.
        currency: String,
        /// The disputed amount.
        amount_minor: i64,
        /// The dispute state.
        status: DisputeStatus,
    },
    /// The object has a PaymentIntent but a shape this crate does not
    /// support (for example a partly captured charge). If the payment is
    /// one of ours, the SQL contract withholds its credit and flags it for
    /// review.
    Unsupported,
    /// A `charge.dispute.*` object with a PaymentIntent but a shape this
    /// crate does not support. The SQL contract withholds the credit as for
    /// [`ChargeChange::Unsupported`] and also stores the dispute as open,
    /// so an operator cannot release the credit while it may be open
    /// (finding P-L3).
    UnsupportedDispute {
        /// The dispute id when the object has one, whatever its prefix.
        dispute_id: Option<String>,
    },
}

/// A refund or dispute fact for one PaymentIntent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChargeFact {
    /// The PaymentIntent (`pi_...`): the only link to a purchase.
    pub payment_id: String,
    /// True for live mode (from the verified event).
    pub livemode: bool,
    /// What changed.
    pub change: ChargeChange,
}

/// Reads a charge-like object of `event_type` leniently. `Err` means
/// "ignored, not ours"; it never fails.
pub(crate) fn charge_fact(
    event_type: &str,
    object: &Value,
    livemode: bool,
    ownership: Ownership<'_>,
) -> Result<ChargeFact, Ignored> {
    let payment_id = optional_id(object.get("payment_intent"))
        .ok()
        .flatten()
        .filter(|id| id.starts_with("pi_"))
        .ok_or(Ignored::NoPayment)?;
    if let Some(marker) = object
        .get("metadata")
        .and_then(|metadata| metadata.get(ownership.metadata_key))
        && marker.as_str() != Some(ownership.metadata_value)
    {
        return Err(Ignored::NotOwned);
    }
    let change = match event_type {
        "charge.refunded" => refunded(object, livemode),
        "refund.failed" | "refund.updated" | "charge.refund.updated" => {
            if text(object, "status") != Some("failed") {
                return Err(Ignored::EventType);
            }
            refund_failed(object)
        }
        _ => dispute(object, livemode).or_else(|| {
            Some(ChargeChange::UnsupportedDispute {
                dispute_id: optional_id(object.get("id")).ok().flatten(),
            })
        }),
    }
    .unwrap_or(ChargeChange::Unsupported);
    Ok(ChargeFact {
        payment_id,
        livemode,
        change,
    })
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn amount(value: &Value, key: &str) -> Option<i64> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .filter(|amount| (1..=i64::from(i32::MAX)).contains(amount))
}

fn money_currency(value: &Value) -> Option<String> {
    text(value, "currency")
        .filter(|value| currency(value))
        .map(Into::into)
}

fn same_mode(value: &Value, livemode: bool) -> bool {
    value.get("livemode").and_then(Value::as_bool) == Some(livemode)
}

fn refunded(value: &Value, livemode: bool) -> Option<ChargeChange> {
    let charged = amount(value, "amount")?;
    let refunded = amount(value, "amount_refunded")?;
    let currency = money_currency(value)?;
    let complete = text(value, "object") == Some("charge")
        && same_mode(value, livemode)
        && value.get("paid").and_then(Value::as_bool) == Some(true)
        && value.get("captured").and_then(Value::as_bool) == Some(true)
        && value.get("amount_captured").and_then(Value::as_i64) == Some(charged)
        && refunded <= charged;
    complete.then_some(ChargeChange::Refunded {
        currency,
        charged_minor: charged,
        refunded_minor: refunded,
    })
}

fn refund_failed(value: &Value) -> Option<ChargeChange> {
    if text(value, "object") != Some("refund") {
        return None;
    }
    Some(ChargeChange::RefundFailed {
        refund_id: optional_id(value.get("id"))
            .ok()
            .flatten()
            .filter(|id| id.starts_with("re_") || id.starts_with("pyr_"))?,
        currency: money_currency(value)?,
        amount_minor: amount(value, "amount")?,
    })
}

fn dispute(value: &Value, livemode: bool) -> Option<ChargeChange> {
    if text(value, "object") != Some("dispute") || !same_mode(value, livemode) {
        return None;
    }
    let status = match text(value, "status")? {
        "won" => DisputeStatus::Won,
        "lost" => DisputeStatus::Lost,
        "warning_closed" => DisputeStatus::InquiryClosed,
        _ => DisputeStatus::Open,
    };
    Some(ChargeChange::Dispute {
        dispute_id: optional_id(value.get("id"))
            .ok()
            .flatten()
            .filter(|id| id.starts_with("dp_") || id.starts_with("du_"))?,
        currency: money_currency(value)?,
        amount_minor: amount(value, "amount")?,
        status,
    })
}
