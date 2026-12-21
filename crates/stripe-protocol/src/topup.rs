//! One-time top-up facts from verified webhooks and from the host's own
//! authenticated session lookups.

use crate::charge::charge_fact;
use crate::json::{required_id, string};
use crate::topup_object::{is_owned, is_topup_session, session_fact, validate_object_mode};
use crate::{
    ChargeFact, Error, MAX_BODY_BYTES, Ownership, Request, SupportedVersion, VerifiedEnvelope,
    digest, verify_envelope,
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

/// A Checkout Session read from the host's own authenticated API call. It
/// is a different type from [`VerifiedTopupEvent`], so it cannot be passed
/// where a verified webhook is required; only [`parse_session_from_own_stripe_call`]
/// makes one, and it is only as trustworthy as the bytes given to that
/// function (see there). Never build one from the success redirect or from
/// a body the browser sent: the success page shows "processing" or does
/// this lookup itself.
///
/// ```compile_fail
/// fn needs_webhook(_: &stripe_protocol::VerifiedTopupEvent) {}
/// fn misuse(lookup: &stripe_protocol::SessionLookup) {
///     needs_webhook(lookup);
/// }
/// ```
#[derive(Clone, Debug)]
pub struct SessionLookup {
    id: String,
    digest: String,
    fact: SessionFact,
    url: Option<String>,
}

impl SessionLookup {
    /// The receipt id: `lookup_<digest>`.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Lowercase hexadecimal SHA-256 of the response body.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// The session fact.
    pub fn fact(&self) -> &SessionFact {
        &self.fact
    }

    /// The hosted page URL while the session is open.
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// Parses Stripe's answer to `request`, which the host sent itself with its
/// secret key: the creation request of [`crate::checkout_request`] or the
/// lookup of [`crate::session_lookup_request`]. The session must carry this
/// application's marker and be the one the request names (same session id
/// for a lookup, same purchase id for a creation).
///
/// **What this proves, and what it cannot.** It proves that `raw` is a
/// well-formed session of this application that answers `request`. It
/// cannot prove where `raw` came from: a pure function sees bytes, not a
/// TLS connection. A body that a browser sent, a webhook's `data.object`,
/// or a copy from a log pass every check, and the marker is no secret (the
/// code is public, the value is easy to guess). Such bytes can credit units
/// that nobody paid for. So pass only the body that the host's own HTTPS
/// client received from `api.stripe.com`, in answer to `request` sent with
/// the secret key, in the same handler; never a body or a session id that
/// a client supplied as the answer.
pub fn parse_session_from_own_stripe_call(
    raw: &[u8],
    request: &Request,
    ownership: Ownership<'_>,
) -> Result<SessionLookup, Error> {
    ownership.validate()?;
    if request.version != SupportedVersion::Checkout2024_06_20 || raw.len() > MAX_BODY_BYTES {
        return Err(Error::Envelope);
    }
    let object: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if !is_owned(&object, ownership) {
        return Err(Error::Identity);
    }
    let fact = session_fact(&object)?;
    let answers = match (request.method, request.path.as_str()) {
        ("GET", path) => path.strip_prefix("/v1/checkout/sessions/") == Some(&fact.session_id),
        ("POST", "/v1/checkout/sessions") => {
            serde_urlencoded::from_str::<Vec<(String, String)>>(&request.body).is_ok_and(|pairs| {
                pairs.iter().any(|(key, value)| {
                    key == "metadata[purchase_id]" && *value == fact.purchase_id
                })
            })
        }
        _ => false,
    };
    if !answers {
        return Err(Error::Identity);
    }
    let url = object.get("url").and_then(Value::as_str).map(Into::into);
    let payload_digest = digest(raw);
    Ok(SessionLookup {
        id: format!("lookup_{payload_digest}"),
        digest: payload_digest,
        fact,
        url,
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
