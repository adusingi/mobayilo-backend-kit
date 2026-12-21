//! One-time top-up facts from verified webhooks (the host's own session
//! lookups are in `lookup`).

use crate::charge::charge_fact;
use crate::topup_object::{is_owned, is_topup_session, session_fact, validate_object_mode};
use crate::{ChargeFact, Error, Ownership, SupportedVersion, VerifiedEnvelope, verify_envelope};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Why a verified event is not for this application. Answer 2xx; there is
/// nothing to store.
pub enum Ignored {
    /// An event type this crate does not read.
    EventType,
    /// The object carries another application's ownership marker, or none.
    NotOwned,
    /// A refund or dispute without a PaymentIntent (for example a charge of
    /// another application made with the legacy Charges API).
    NoPayment,
    /// A Checkout Session with this application's marker that is not a
    /// top-up: another mode (the subscription Checkout of the same
    /// application) or no `metadata[purchase_id]`. Sharing one marker
    /// between the top-up and the subscription crates is therefore safe.
    NotTopup,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What a verified top-up event means for the host.
pub enum TopupFact {
    /// A Checkout Session of this application changed state.
    Session(SessionFact),
    /// A refund, a failed refund or a dispute of a PaymentIntent. The host
    /// matches it to a purchase by `payment_id` only (in the SQL contract);
    /// a payment of another application then matches nothing.
    Charge(ChargeFact),
    /// Not for this application: answer 2xx.
    Ignored(Ignored),
}

#[derive(Clone, Debug)]
/// A signature-verified top-up webhook and its fact. Only
/// [`verify_topup_event`] makes one.
pub struct VerifiedTopupEvent {
    envelope: VerifiedEnvelope,
    fact: TopupFact,
}

impl VerifiedTopupEvent {
    /// The event id (`evt_...`).
    pub fn id(&self) -> &str {
        self.envelope.id()
    }

    /// Lowercase hexadecimal SHA-256 of the raw body.
    pub fn digest(&self) -> &str {
        self.envelope.digest()
    }

    /// The event type, for example `checkout.session.completed`.
    pub fn event_type(&self) -> &str {
        self.envelope.event_type()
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

const SESSION_EVENTS: [&str; 4] = [
    "checkout.session.completed",
    "checkout.session.async_payment_succeeded",
    "checkout.session.async_payment_failed",
    "checkout.session.expired",
];

const CHARGE_EVENTS: [&str; 9] = [
    "charge.refunded",
    "refund.failed",
    "refund.updated",
    "charge.refund.updated",
    "charge.dispute.created",
    "charge.dispute.updated",
    "charge.dispute.closed",
    "charge.dispute.funds_withdrawn",
    "charge.dispute.funds_reinstated",
];

/// Verifies a webhook and interprets only one-time top-up facts.
///
/// Errors only for a bad signature, a configuration fault, or a top-up
/// object of this application that it cannot read ([`Error::answer`] says
/// how to answer). Sessions of another application, sessions of this
/// application that are not top-ups (subscription Checkout), unknown event
/// types, and refunds or disputes without a PaymentIntent are
/// [`TopupFact::Ignored`].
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
    let kind = envelope.event_type();
    let fact = if SESSION_EVENTS.contains(&kind) {
        if !is_owned(envelope.object(), ownership) {
            TopupFact::Ignored(Ignored::NotOwned)
        } else if !is_topup_session(envelope.object()) {
            TopupFact::Ignored(Ignored::NotTopup)
        } else {
            validate_object_mode(envelope.object(), "checkout.session", envelope.livemode())?;
            TopupFact::Session(session_event_fact(kind, envelope.object())?)
        }
    } else if CHARGE_EVENTS.contains(&kind) {
        match charge_fact(kind, envelope.object(), envelope.livemode(), ownership) {
            Ok(fact) => TopupFact::Charge(fact),
            Err(reason) => TopupFact::Ignored(reason),
        }
    } else {
        TopupFact::Ignored(Ignored::EventType)
    };
    Ok(VerifiedTopupEvent { envelope, fact })
}

fn session_event_fact(kind: &str, object: &Value) -> Result<SessionFact, Error> {
    let mut fact = session_fact(object)?;
    fact.state = match kind {
        "checkout.session.async_payment_succeeded" if fact.state == SessionState::Paid => {
            SessionState::Paid
        }
        "checkout.session.async_payment_failed" => SessionState::Failed,
        "checkout.session.expired" if fact.state == SessionState::Expired => SessionState::Expired,
        "checkout.session.completed"
            if matches!(fact.state, SessionState::Paid | SessionState::Pending) =>
        {
            fact.state
        }
        _ => return Err(Error::Envelope),
    };
    Ok(fact)
}
