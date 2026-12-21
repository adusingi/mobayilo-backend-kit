//! Verified lifecycle webhooks and the choice of the current subscription.

use crate::fact::{parse_fact, validate_fact};
use crate::fields::valid_time;
use crate::{Error, ExpectedSubscription, SubscriptionFact, VERSION};
use stripe_protocol::{SupportedVersion, VerifiedEnvelope};

#[derive(Clone, Debug)]
/// A signature-verified webhook; for a recognized subscription event it also
/// holds the parsed snapshot.
pub struct VerifiedLifecycleEvent {
    envelope: VerifiedEnvelope,
    incoming: Option<SubscriptionFact>,
}

impl VerifiedLifecycleEvent {
    /// True for `customer.subscription.created`, `updated`, `deleted`, `paused`
    /// and `resumed`.
    pub fn recognized(&self) -> bool {
        self.incoming.is_some()
    }

    /// The event id; the host must refuse a second event with the same id.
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

    /// The subscription snapshot in the event, for a recognized event.
    pub fn incoming(&self) -> Option<&SubscriptionFact> {
        self.incoming.as_ref()
    }
}

/// Verifies the raw body through `stripe-protocol`'s single HMAC implementation.
/// Unknown event kinds are inert. Recognized events require complete owned data.
pub fn verify_lifecycle_event(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    version: SupportedVersion,
    expected: ExpectedSubscription<'_>,
) -> Result<VerifiedLifecycleEvent, Error> {
    if version != VERSION {
        return Err(Error::InvalidVersion);
    }
    let envelope = stripe_protocol::verify_envelope(raw, signature_header, secrets, now, version)
        .map_err(|_| Error::InvalidEvent)?;
    let recognized = matches!(
        envelope.event_type(),
        "customer.subscription.created"
            | "customer.subscription.updated"
            | "customer.subscription.deleted"
            | "customer.subscription.paused"
            | "customer.subscription.resumed"
    );
    if !recognized {
        return Ok(VerifiedLifecycleEvent {
            envelope,
            incoming: None,
        });
    }
    if !envelope.id().starts_with("evt_")
        || envelope
            .event_created()
            .is_none_or(|created| !valid_time(created))
        || envelope.livemode() != expected.livemode
    {
        return Err(Error::InvalidEvent);
    }
    let incoming = parse_fact(envelope.object(), expected)?;
    Ok(VerifiedLifecycleEvent {
        envelope,
        incoming: Some(incoming),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// The durable receipt of one lifecycle event.
pub struct Receipt {
    /// The event id.
    pub id: String,
    /// SHA-256 of the raw body.
    pub digest: String,
    /// The event type.
    pub event_type: String,
    /// Event creation time, for audit.
    pub event_created: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Why the incoming subscription does not replace the current one.
pub enum LifecycleReason {
    /// The current subscription is not terminal; it stays current.
    CurrentNonterminalWins,
    /// The incoming subscription was created before the current one.
    OlderReplacement,
    /// Both were created at the same second and the incoming one is terminal.
    EqualCreatedTerminalReplacement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What the host stores for the event.
pub enum LifecycleEffect {
    /// Store this fact as the current subscription.
    Apply(SubscriptionFact),
    /// Store only the receipt.
    RecordOnly(LifecycleReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// The result of [`decide_lifecycle`].
pub struct LifecycleDecision {
    /// The receipt to insert.
    pub receipt: Receipt,
    /// The state change.
    pub effect: LifecycleEffect,
}

#[derive(Clone, Copy, Debug)]
/// What the host stores now, read under its serialization lock.
pub enum CurrentState<'a> {
    /// No subscription is stored.
    NoLocalSubscription,
    /// The stored subscription is the incoming one.
    IncomingIsCurrent,
    /// Another subscription of the same user is stored.
    Replacement {
        /// The stored subscription, fetched fresh from the provider.
        current: &'a SubscriptionFact,
    },
}

/// Chooses current subscription state from provider facts fetched while the
/// host holds its local serialization lock. Event creation time is audit-only.
pub fn decide_lifecycle(
    event: &VerifiedLifecycleEvent,
    latest_incoming: &SubscriptionFact,
    current: CurrentState<'_>,
) -> Result<Option<LifecycleDecision>, Error> {
    let Some(snapshot) = event.incoming() else {
        return Ok(None);
    };
    let event_created = event.event_created().ok_or(Error::InvalidEvent)?;
    if latest_incoming.subscription_id != snapshot.subscription_id
        || latest_incoming.customer_id != snapshot.customer_id
        || latest_incoming.user_id != snapshot.user_id
        || latest_incoming.price_id != snapshot.price_id
        || latest_incoming.quantity != 1
        || latest_incoming.livemode != snapshot.livemode
    {
        return Err(Error::InvalidProviderFact);
    }
    validate_fact(latest_incoming)?;

    let effect = match current {
        CurrentState::NoLocalSubscription | CurrentState::IncomingIsCurrent => {
            LifecycleEffect::Apply(latest_incoming.clone())
        }
        CurrentState::Replacement { current } => {
            validate_fact(current)?;
            if current.subscription_id == latest_incoming.subscription_id {
                return Err(Error::MissingCurrentSubscription);
            }
            if current.customer_id != latest_incoming.customer_id
                || current.user_id != latest_incoming.user_id
                || current.price_id != latest_incoming.price_id
                || current.livemode != latest_incoming.livemode
            {
                return Err(Error::InvalidProviderFact);
            }
            if !current.status.terminal() {
                LifecycleEffect::RecordOnly(LifecycleReason::CurrentNonterminalWins)
            } else if latest_incoming.created < current.created {
                LifecycleEffect::RecordOnly(LifecycleReason::OlderReplacement)
            } else if latest_incoming.created == current.created
                && latest_incoming.status.terminal()
            {
                LifecycleEffect::RecordOnly(LifecycleReason::EqualCreatedTerminalReplacement)
            } else {
                LifecycleEffect::Apply(latest_incoming.clone())
            }
        }
    };
    Ok(Some(LifecycleDecision {
        receipt: Receipt {
            id: event.id().into(),
            digest: event.digest().into(),
            event_type: event.event_type().into(),
            event_created,
        },
        effect,
    }))
}
