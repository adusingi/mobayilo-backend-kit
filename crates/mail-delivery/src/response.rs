//! Classification of one provider response into a delivery outcome.

use crate::MAX_RESPONSE_BYTES;
use serde::Deserialize;

/// Bounded provider request identity carried by an accepted response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRequestId(pub(crate) String);

impl ProviderRequestId {
    /// Returns the id: 1 to 128 bytes of `[A-Za-z0-9_.:-]`, as checked when
    /// the response was classified.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why an observed operation cannot prove acceptance or non-delivery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    /// The host deadline or the transport timeout ran out.
    Timeout,
    /// The connection, TLS handshake or body read failed, or the request
    /// could not be built.
    Network,
    /// The provider answered with a 5xx status.
    ProviderUnavailable,
    /// The provider answered 408, 409 or 429: the message may or may not
    /// have been accepted.
    AmbiguousStatus,
    /// A status outside 2xx, 4xx and 5xx (for example a redirect, which is
    /// never followed).
    UnexpectedStatus,
    /// A 2xx status without the provider's success shape: for ZeptoMail
    /// exactly one `EM_104` entry and a valid request id, for Mailpit a valid
    /// `ID`.
    MalformedSuccess,
    /// The response body exceeds [`MAX_RESPONSE_BYTES`].
    ResponseTooLarge,
}

/// Result of one provider attempt. `Accepted` means provider acceptance only,
/// not inbox delivery; `Unknown` must not be interpreted as safe to resend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryOutcome {
    /// The provider accepted the message for delivery.
    Accepted {
        /// The provider's id for this request, for support and reconciliation.
        provider_request_id: ProviderRequestId,
    },
    /// The provider refused the request with a 4xx status other than 408,
    /// 409 or 429; the message was not accepted.
    Rejected {
        /// The HTTP status code.
        status: u16,
    },
    /// The attempt may or may not have been accepted.
    Unknown {
        /// Why acceptance cannot be decided.
        reason: UnknownReason,
    },
}

/// Classifies a fully captured, bounded ZeptoMail response without
/// retaining its body.
pub fn classify_response(status: u16, content_length: Option<u64>, body: &[u8]) -> DeliveryOutcome {
    classify(status, content_length, body, accepted_response)
}

/// Classifies a fully captured, bounded Mailpit response without retaining
/// its body. Success is a 2xx with `{"ID": "<id>"}`; other statuses follow
/// the same rules as [`classify_response`].
pub fn classify_mailpit_response(
    status: u16,
    content_length: Option<u64>,
    body: &[u8],
) -> DeliveryOutcome {
    classify(status, content_length, body, accepted_mailpit_response)
}

fn classify(
    status: u16,
    content_length: Option<u64>,
    body: &[u8],
    accepted: fn(&[u8]) -> Option<DeliveryOutcome>,
) -> DeliveryOutcome {
    if content_length.is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
        || body.len() > MAX_RESPONSE_BYTES
    {
        return DeliveryOutcome::Unknown {
            reason: UnknownReason::ResponseTooLarge,
        };
    }
    if (200..=299).contains(&status) {
        return accepted(body).unwrap_or(DeliveryOutcome::Unknown {
            reason: UnknownReason::MalformedSuccess,
        });
    }
    if (400..=499).contains(&status) {
        return if matches!(status, 408 | 409 | 429) {
            DeliveryOutcome::Unknown {
                reason: UnknownReason::AmbiguousStatus,
            }
        } else {
            DeliveryOutcome::Rejected { status }
        };
    }
    if (500..=599).contains(&status) {
        return DeliveryOutcome::Unknown {
            reason: UnknownReason::ProviderUnavailable,
        };
    }
    DeliveryOutcome::Unknown {
        reason: UnknownReason::UnexpectedStatus,
    }
}

#[derive(Deserialize)]
struct SuccessBody {
    data: Vec<SuccessData>,
    request_id: String,
}

#[derive(Deserialize)]
struct SuccessData {
    code: String,
}

fn accepted_response(body: &[u8]) -> Option<DeliveryOutcome> {
    let body: SuccessBody = serde_json::from_slice(body).ok()?;
    if body.data.len() != 1 || body.data[0].code != "EM_104" || !provider_id(&body.request_id) {
        return None;
    }
    Some(DeliveryOutcome::Accepted {
        provider_request_id: ProviderRequestId(body.request_id),
    })
}

#[derive(Deserialize)]
struct MailpitSuccess {
    #[serde(rename = "ID")]
    id: String,
}

fn accepted_mailpit_response(body: &[u8]) -> Option<DeliveryOutcome> {
    let body: MailpitSuccess = serde_json::from_slice(body).ok()?;
    provider_id(&body.id).then_some(DeliveryOutcome::Accepted {
        provider_request_id: ProviderRequestId(body.id),
    })
}

fn provider_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':'))
}
