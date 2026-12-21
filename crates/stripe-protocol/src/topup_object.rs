//! Readers of Checkout Session and Charge objects inside a top-up event.

use crate::checkout::currency;
use crate::json::{number, optional_id, required_id, string};
use crate::{Error, Ownership, SessionFact, SessionState};
use serde_json::Value;

pub(crate) fn validate_object_mode(
    value: &Value,
    object: &str,
    livemode: bool,
) -> Result<(), Error> {
    if string(value, "object")? != object {
        return Err(Error::Envelope);
    }
    if value.get("livemode").and_then(Value::as_bool) != Some(livemode) {
        return Err(Error::Mode);
    }
    Ok(())
}

/// True only if the object's metadata holds this application's marker. Any
/// other shape (no metadata, another value, not a string) is "not ours".
pub(crate) fn is_owned(value: &Value, ownership: Ownership<'_>) -> bool {
    value
        .get("metadata")
        .and_then(|metadata| metadata.get(ownership.metadata_key))
        .and_then(Value::as_str)
        == Some(ownership.metadata_value)
}

/// True for a session that a top-up request made: `mode` is `payment` and
/// `metadata[purchase_id]` is present. The subscription Checkout of the same
/// application (same marker) is not a top-up and is ignored, not an error.
pub(crate) fn is_topup_session(value: &Value) -> bool {
    value.get("mode").and_then(Value::as_str) == Some("payment")
        && value
            .get("metadata")
            .and_then(|metadata| metadata.get("purchase_id"))
            .is_some_and(|id| !id.is_null())
}

pub(crate) fn session_fact(value: &Value) -> Result<SessionFact, Error> {
    if string(value, "object")? != "checkout.session" || string(value, "mode")? != "payment" {
        return Err(Error::Envelope);
    }
    let status = string(value, "status")?;
    let payment_status = string(value, "payment_status")?;
    let state = match (status, payment_status) {
        ("complete", "paid") => SessionState::Paid,
        ("open" | "complete", "unpaid" | "no_payment_required") => SessionState::Pending,
        ("expired", "unpaid" | "no_payment_required") => SessionState::Expired,
        _ => return Err(Error::Envelope),
    };
    let amount_minor = number(value, "amount_total")?;
    let currency_value = string(value, "currency")?;
    if amount_minor <= 0 || !currency(currency_value) {
        return Err(Error::Envelope);
    }
    Ok(SessionFact {
        session_id: required_id(value, "id")?,
        purchase_id: value
            .get("metadata")
            .and_then(|metadata| metadata.get("purchase_id"))
            .map(|id| optional_id(Some(id)))
            .transpose()?
            .flatten()
            .ok_or(Error::Identity)?,
        target_id: required_id(value, "client_reference_id")?,
        customer_id: optional_id(value.get("customer"))?,
        payment_id: optional_id(value.get("payment_intent"))?,
        amount_minor,
        currency: currency_value.into(),
        livemode: value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or(Error::Envelope)?,
        state,
    })
}
