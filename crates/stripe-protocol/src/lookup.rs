//! Answers to the host's own authenticated API calls: a Checkout Session
//! (creation or lookup) and the account.

use crate::json::{required_id, string};
use crate::topup_object::{is_owned, session_fact};
use crate::{Error, MAX_BODY_BYTES, Ownership, Request, SessionFact, SupportedVersion, digest};
use serde_json::Value;

/// A Checkout Session read from the host's own authenticated API call. It
/// is a different type from [`VerifiedTopupEvent`](crate::VerifiedTopupEvent), so it cannot be passed
/// where a verified webhook is required; only [`parse_session_from_own_stripe_call`]
/// makes one, and it is only as trustworthy as the bytes given to that
/// function (see there). Never build one from the success redirect or from
/// a body the browser sent: the success page shows "processing" or does
/// this lookup itself.
///
/// ```compile_fail,E0308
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
