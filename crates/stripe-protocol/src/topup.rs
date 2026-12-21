//! One-time top-up facts from verified webhooks and authenticated lookups.

use crate::checkout::currency;
use crate::json::{number, optional_id, required_id, string};
use crate::{
    Error, MAX_BODY_BYTES, Ownership, SupportedVersion, VerifiedEnvelope, digest, verify_envelope,
};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Payment state of a Checkout Session, read from `status` and
/// `payment_status` and checked against the event type.
pub enum SessionState {
    /// `complete` and `paid`: the money is collected.
    Paid,
    /// `open` or `complete` without payment yet (for example a delayed method).
    Pending,
    /// A `checkout.session.async_payment_failed` event: the delayed payment failed.
    Failed,
    /// `expired` without payment.
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// The economic facts of one owned Checkout Session.
pub struct SessionFact {
    /// The Checkout Session id (`cs_...`).
    pub session_id: String,
    /// The host's purchase id from `metadata[purchase_id]`.
    pub purchase_id: String,
    /// The host's target id from `client_reference_id`.
    pub target_id: String,
    /// The Stripe customer, if any.
    pub customer_id: Option<String>,
    /// The PaymentIntent (`pi_...`), if one exists yet.
    pub payment_id: Option<String>,
    /// `amount_total` in minor units; always positive.
    pub amount_minor: i64,
    /// Lowercase ISO 4217 currency.
    pub currency: String,
    /// True for live mode.
    pub livemode: bool,
    /// The payment state.
    pub state: SessionState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// The refund state of one fully captured charge, from `charge.refunded`.
pub struct RefundFact {
    /// The PaymentIntent of the charge.
    pub payment_id: String,
    /// Lowercase ISO 4217 currency.
    pub currency: String,
    /// The captured amount, equal to the charge amount.
    pub charged_minor: i64,
    /// The total refunded so far (cumulative, not this refund alone); between 1
    /// and `charged_minor`.
    pub refunded_minor: i64,
    /// True for live mode.
    pub livemode: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What a verified top-up event means for the host.
pub enum TopupFact {
    /// A Checkout Session of this application changed state.
    Session(SessionFact),
    /// A charge was refunded. The ownership marker is not checked here: the host
    /// must match `payment_id` to a purchase it recorded.
    Refund(RefundFact),
    /// An event type this module does not use, or a session of another application.
    Ignored,
}

#[derive(Clone, Debug)]
/// A signature-verified (or authenticated lookup) top-up event and its fact.
pub struct VerifiedTopupEvent {
    envelope: VerifiedEnvelope,
    fact: TopupFact,
}

impl VerifiedTopupEvent {
    /// The event id, or `lookup_<digest>` for an authenticated lookup.
    pub fn id(&self) -> &str {
        self.envelope.id()
    }

    /// Lowercase hexadecimal SHA-256 of the raw body.
    pub fn digest(&self) -> &str {
        self.envelope.digest()
    }

    /// The API version the payload was checked against.
    pub fn version(&self) -> SupportedVersion {
        self.envelope.version()
    }

    /// True for live mode.
    pub fn livemode(&self) -> bool {
        self.envelope.livemode()
    }

    /// The interpreted fact.
    pub fn fact(&self) -> &TopupFact {
        &self.fact
    }
}

/// Verifies a webhook and interprets only one-time top-up facts. Recognized
/// foreign Checkout events are inert. Once the ownership marker matches,
/// malformed facts are errors rather than ignored events.
pub fn verify_topup_event(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    version: SupportedVersion,
    ownership: Ownership<'_>,
) -> Result<VerifiedTopupEvent, Error> {
    ownership.validate()?;
    if version != SupportedVersion::Checkout2024_06_20 {
        return Err(Error::Envelope);
    }
    let envelope = verify_envelope(raw, signature_header, secrets, now, version)?;
    let fact = match envelope.event_type() {
        "checkout.session.completed"
        | "checkout.session.async_payment_succeeded"
        | "checkout.session.async_payment_failed"
        | "checkout.session.expired" => {
            validate_object_mode(envelope.object(), "checkout.session", envelope.livemode())?;
            if !is_owned(envelope.object(), ownership)? {
                TopupFact::Ignored
            } else {
                let mut fact = session_fact(envelope.object())?;
                fact.state = match envelope.event_type() {
                    "checkout.session.async_payment_succeeded"
                        if fact.state == SessionState::Paid =>
                    {
                        SessionState::Paid
                    }
                    "checkout.session.async_payment_failed" => SessionState::Failed,
                    "checkout.session.expired" if fact.state == SessionState::Expired => {
                        SessionState::Expired
                    }
                    "checkout.session.completed"
                        if matches!(fact.state, SessionState::Paid | SessionState::Pending) =>
                    {
                        fact.state
                    }
                    _ => return Err(Error::Envelope),
                };
                TopupFact::Session(fact)
            }
        }
        "charge.refunded" => {
            validate_object_mode(envelope.object(), "charge", envelope.livemode())?;
            TopupFact::Refund(refund_fact(envelope.object())?)
        }
        _ => TopupFact::Ignored,
    };
    Ok(VerifiedTopupEvent { envelope, fact })
}

/// Parses a Checkout response received through an authenticated, owned
/// provider transport. This function does not authenticate the transport.
pub fn parse_authenticated_topup_lookup(
    raw: &[u8],
    version: SupportedVersion,
    ownership: Ownership<'_>,
) -> Result<VerifiedTopupEvent, Error> {
    ownership.validate()?;
    if version != SupportedVersion::Checkout2024_06_20 {
        return Err(Error::Envelope);
    }
    if raw.len() > MAX_BODY_BYTES {
        return Err(Error::Envelope);
    }
    let object: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if !is_owned(&object, ownership)? {
        return Err(Error::Identity);
    }
    let fact = session_fact(&object)?;
    let payload_digest = digest(raw);
    Ok(VerifiedTopupEvent {
        envelope: VerifiedEnvelope {
            id: format!("lookup_{payload_digest}"),
            payload_digest,
            version,
            livemode: fact.livemode,
            event_type: "authenticated.checkout.session.lookup".into(),
            event_created: None,
            object,
        },
        fact: TopupFact::Session(fact),
    })
}

/// Extracts an account ID from an authenticated `GET /v1/account` response.
/// Comparing it to configured ownership remains the host's responsibility.
pub fn authenticated_account_id(raw: &[u8]) -> Result<String, Error> {
    if raw.len() > MAX_BODY_BYTES {
        return Err(Error::Envelope);
    }
    let value: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if string(&value, "object")? != "account" {
        return Err(Error::Envelope);
    }
    let id = required_id(&value, "id")?;
    if !id.starts_with("acct_") {
        return Err(Error::Identity);
    }
    Ok(id)
}

fn validate_object_mode(value: &Value, object: &str, livemode: bool) -> Result<(), Error> {
    if string(value, "object")? != object {
        return Err(Error::Envelope);
    }
    if value.get("livemode").and_then(Value::as_bool) != Some(livemode) {
        return Err(Error::Mode);
    }
    Ok(())
}

fn is_owned(value: &Value, ownership: Ownership<'_>) -> Result<bool, Error> {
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

fn session_fact(value: &Value) -> Result<SessionFact, Error> {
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

fn refund_fact(value: &Value) -> Result<RefundFact, Error> {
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
