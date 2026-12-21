//! Readers of Checkout Session and Charge objects inside a top-up event.

use crate::checkout::currency;
use crate::json::{number, optional_id, required_id, string};
use crate::{Error, Ownership, RefundFact, SessionFact, SessionState};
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

pub(crate) fn is_owned(value: &Value, ownership: Ownership<'_>) -> Result<bool, Error> {
    let Some(metadata) = value.get("metadata") else {
        return Ok(false);
    };
    let metadata = metadata.as_object().ok_or(Error::Envelope)?;
    match metadata.get(ownership.metadata_key) {
        None => Ok(false),
        Some(value) => value
            .as_str()
            .map(|value| value == ownership.metadata_value)
            .ok_or(Error::Envelope),
    }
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

pub(crate) fn refund_fact(value: &Value) -> Result<RefundFact, Error> {
    let amount = number(value, "amount")?;
    let captured = number(value, "amount_captured")?;
    let refunded = number(value, "amount_refunded")?;
    let currency_value = string(value, "currency")?;
    if value.get("paid").and_then(Value::as_bool) != Some(true)
        || value.get("captured").and_then(Value::as_bool) != Some(true)
        || amount <= 0
        || captured != amount
        || refunded <= 0
        || refunded > captured
        || !currency(currency_value)
    {
        return Err(Error::Envelope);
    }
    Ok(RefundFact {
        payment_id: required_id(value, "payment_intent")?,
        currency: currency_value.into(),
        charged_minor: captured,
        refunded_minor: refunded,
        livemode: value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or(Error::Envelope)?,
    })
}
