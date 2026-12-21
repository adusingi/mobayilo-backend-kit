//! Runtime-neutral Stripe protocol facts for one-time top-ups.
//!
//! Hosts own credentials, clocks, transport, persistence, account mapping,
//! authorization, product policy and refund policy. Requests carry an explicit
//! supported Stripe version. A [`VerifiedEnvelope`] can only be created by
//! raw-body signature verification, so later modules can reuse the HMAC and
//! envelope checks without reimplementing them.
//!
//! Modules: `checkout` builds Checkout requests, `checkout_check` re-checks a
//! stored one, `envelope` verifies webhook signatures, `topup` reads one-time
//! top-up facts, `lookup` reads the answers to the host's own calls,
//! `charge` reads refunds and disputes, [`sql`] holds the
//! statement type that the payment crates share.

use sha2::{Digest, Sha256};

mod charge;
mod checkout;
mod checkout_check;
mod envelope;
mod json;
mod lookup;
pub mod sql;
mod topup;
mod topup_object;

pub use charge::{ChargeChange, ChargeFact, DisputeStatus};
pub use checkout::{Checkout, Ownership, ReturnOrigin, checkout_request, idempotency_key};
pub use checkout_check::{
    ExpectedCheckoutRequest, checkout_request_matches, session_lookup_request,
};
pub use envelope::{VerifiedEnvelope, check_secrets, verify_envelope};
pub use lookup::{SessionLookup, authenticated_account_id, parse_session_from_own_stripe_call};
pub use topup::{
    Ignored, SessionFact, SessionState, TopupFact, VerifiedTopupEvent, verify_topup_event,
};

/// Largest accepted webhook or authenticated lookup body.
pub const MAX_BODY_BYTES: usize = 64 * 1024;
/// Maximum accepted difference between provider and host epoch seconds.
pub const SIGNATURE_TOLERANCE_SECONDS: u64 = 300;
/// Stripe may discard idempotency keys after at least this interval.
pub const IDEMPOTENCY_WINDOW_SECONDS: i64 = 24 * 60 * 60;

/// Provider response schema explicitly supported by this module.
///
/// Each product schema has an explicit variant; parsers must reject variants
/// belonging to another product instead of silently reinterpreting them.
/// The webhook endpoint in the Stripe dashboard must be created with the
/// same API version, or every event is refused (see the crate README).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportedVersion {
    /// Stripe API version `2024-06-20`, used for one-time Checkout top-ups.
    Checkout2024_06_20,
    /// Stripe API version `2026-08-26.dahlia`, used for subscriptions.
    Subscription2026_08_26Dahlia,
}

impl SupportedVersion {
    /// The version string Stripe sends in `api_version` and expects in the
    /// `Stripe-Version` header.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Checkout2024_06_20 => "2024-06-20",
            Self::Subscription2026_08_26Dahlia => "2026-08-26.dahlia",
        }
    }
}

/// How the webhook endpoint answers Stripe. Stripe retries every answer that
/// is not 2xx for up to three days, then disables an endpoint that keeps
/// failing; so only our own faults may answer 5xx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// 2xx: the event is stored, or it is not ours (another application,
    /// another event type) and there is nothing to store.
    Accept,
    /// 5xx: our side failed (storage, configuration, an own object this
    /// crate cannot read). Stripe sends the event again; alert an operator.
    Retry,
    /// 400: the signature is wrong. The request does not come from Stripe.
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Fixed error categories. No variant carries the rejected input, a secret or
/// a provider body.
pub enum Error {
    /// A host-supplied value failed validation (also: no configured webhook
    /// secret is usable); no request was built.
    InvalidInput,
    /// The signature header, the timestamp or every signature failed
    /// verification.
    Signature,
    /// The payload is not valid JSON of the expected shape, version, type or state.
    Envelope,
    /// A required provider id is missing or malformed, or the object does not
    /// belong to this application.
    Identity,
    /// The object's `livemode` differs from the event's `livemode`.
    Mode,
}

impl Error {
    /// The webhook answer for this error: [`Answer::Reject`] for a bad
    /// signature, [`Answer::Retry`] for everything else (a fault on our side,
    /// or an object of this application that cannot be read).
    pub const fn answer(self) -> Answer {
        match self {
            Self::Signature => Answer::Reject,
            _ => Answer::Retry,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}

/// Canonical provider request. The host adds credentials during transport.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// HTTP method: `POST` or `GET`.
    pub method: &'static str,
    /// Path under `https://api.stripe.com`, for example `/v1/checkout/sessions`.
    pub path: String,
    /// Form-encoded body; empty for `GET`. It can hold a customer email, so
    /// `Debug` prints only its length.
    pub body: String,
    /// Value for the `Idempotency-Key` header; reuse it on every retry.
    pub idempotency_key: Option<String>,
    /// Value for the `Stripe-Version` header.
    pub version: SupportedVersion,
}

impl std::fmt::Debug for Request {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Request")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("body_bytes", &self.body.len())
            .field("idempotency_key", &self.idempotency_key)
            .field("version", &self.version)
            .finish()
    }
}

/// True when `value` is a safe opaque id: 1 to 200 bytes of ASCII letters,
/// digits, `_` and `-`.
pub fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

/// Lowercase hexadecimal SHA-256 of `bytes`; used as the payload digest of a
/// verified event.
pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
