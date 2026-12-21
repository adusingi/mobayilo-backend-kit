//! Step 1 of a subscription webhook: verify the signature and read the
//! verified ids, before any lookup of the host's own rows.

use crate::fields::{prefixed_id, valid_time};
use crate::{Error, VERSION};
use serde_json::Value;
use stripe_protocol::{Ownership, VerifiedEnvelope};

/// The event types this crate reads; each carries a subscription object.
pub const SUBSCRIPTION_EVENTS: [&str; 5] = [
    "customer.subscription.created",
    "customer.subscription.updated",
    "customer.subscription.deleted",
    "customer.subscription.paused",
    "customer.subscription.resumed",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Why a verified event is not for this application. Answer 2xx.
pub enum Ignored {
    /// An event type this crate does not read.
    EventType,
    /// The subscription carries another application's marker, or none.
    NotOwned,
}

/// A signature-verified subscription event of this application. It holds
/// only the verified ids: the state to store comes from a fresh lookup
/// ([`crate::FetchedSubscription`]), never from the event's snapshot.
#[derive(Clone, Debug)]
pub struct VerifiedLifecycleEvent {
    envelope: VerifiedEnvelope,
    subscription_id: String,
    customer_id: String,
}

impl VerifiedLifecycleEvent {
    /// The event id (`evt_...`).
    pub fn id(&self) -> &str {
        self.envelope.id()
    }

    /// Lowercase hexadecimal SHA-256 of the raw body.
    pub fn digest(&self) -> &str {
        self.envelope.digest()
    }

    /// The event type.
    pub fn event_type(&self) -> &str {
        self.envelope.event_type()
    }

    /// Event creation time; audit data only, never used for ordering.
    pub fn event_created(&self) -> Option<i64> {
        self.envelope.event_created()
    }

    /// True for live mode.
    pub fn livemode(&self) -> bool {
        self.envelope.livemode()
    }

    /// The subscription (`sub_...`): fetch it with
    /// [`crate::subscription_lookup_request`].
    pub fn subscription_id(&self) -> &str {
        &self.subscription_id
    }

    /// The customer (`cus_...`): load the host's own customer row by it.
    pub fn customer_id(&self) -> &str {
        &self.customer_id
    }
}

/// The result of [`verify_subscription_event`].
#[derive(Clone, Debug)]
pub enum SubscriptionEvent {
    /// Not for this application: answer 2xx and store nothing.
    Ignored(Ignored),
    /// An event of this application: load the customer row, fetch the
    /// subscription, then call [`crate::decide_lifecycle`].
    Lifecycle(VerifiedLifecycleEvent),
}

/// True only if the object's metadata holds this application's marker.
pub(crate) fn is_owned(value: &Value, ownership: Ownership<'_>) -> bool {
    value
        .get("metadata")
        .and_then(|metadata| metadata.get(ownership.metadata_key))
        .and_then(Value::as_str)
        == Some(ownership.metadata_value)
}

/// Verifies the raw body through `stripe-protocol` and reads the ids.
///
/// It needs nothing from the host's database, so the host never parses an
/// unverified body. Events of another application on a shared Stripe
/// account and unknown event types are [`SubscriptionEvent::Ignored`].
/// Errors say how to answer ([`Error::answer`]).
pub fn verify_subscription_event(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    ownership: Ownership<'_>,
) -> Result<SubscriptionEvent, Error> {
    ownership.validate().map_err(|_| Error::InvalidInput)?;
    let envelope = stripe_protocol::verify_envelope(raw, signature_header, secrets, now, VERSION)
        .map_err(|error| match error {
        stripe_protocol::Error::Signature => Error::Signature,
        stripe_protocol::Error::InvalidInput => Error::InvalidInput,
        _ => Error::InvalidEvent,
    })?;
    if !SUBSCRIPTION_EVENTS.contains(&envelope.event_type()) {
        return Ok(SubscriptionEvent::Ignored(Ignored::EventType));
    }
    let object = envelope.object();
    if !is_owned(object, ownership) {
        return Ok(SubscriptionEvent::Ignored(Ignored::NotOwned));
    }
    let id = |key: &str, prefix: &str| {
        object
            .get(key)
            .and_then(|value| value.as_str().or_else(|| value.get("id")?.as_str()))
            .filter(|value| prefixed_id(value, prefix))
            .map(String::from)
            .ok_or(Error::InvalidProviderFact)
    };
    if !envelope.id().starts_with("evt_")
        || envelope
            .event_created()
            .is_none_or(|created| !valid_time(created))
        || object.get("object").and_then(Value::as_str) != Some("subscription")
    {
        return Err(Error::InvalidEvent);
    }
    let subscription_id = id("id", "sub_")?;
    let customer_id = id("customer", "cus_")?;
    Ok(SubscriptionEvent::Lifecycle(VerifiedLifecycleEvent {
        envelope,
        subscription_id,
        customer_id,
    }))
}
