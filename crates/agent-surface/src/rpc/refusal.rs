//! The JSON-RPC answers that come before any method runs: a body that is
//! too large (413), a rate limit of the host (429 with `Retry-After`), and
//! the host's refusal of the caller (401 with its challenge, or 403).

use serde_json::Value;

use super::{FORBIDDEN, INVALID_REQUEST, RATE_LIMITED, RpcError, UNAUTHORIZED};
use crate::http::{Admission, MAX_BODY_BYTES, Response};

/// The seconds of a rate limit of the host, if the caller is over it.
pub(crate) fn limit(admission: &Admission) -> Option<u32> {
    match admission {
        Admission::RateLimited { retry_after_secs } => Some(*retry_after_secs),
        _ => None,
    }
}

/// The answer to a body above [`MAX_BODY_BYTES`]: 429 when the caller is
/// over its rate limit, else 413. `None` for a body that fits. Nothing of
/// such a body is read.
pub(crate) fn oversized(
    body_len: usize,
    admission: &Admission,
    id: Option<&Value>,
) -> Option<Response> {
    if body_len <= MAX_BODY_BYTES {
        return None;
    }
    Some(limit(admission).map_or_else(
        || {
            let message = format!("Body is larger than {MAX_BODY_BYTES} bytes");
            RpcError::new(INVALID_REQUEST, message).response(id, 413)
        },
        |secs| rate_limited(secs, id),
    ))
}

/// 429 with `Retry-After`.
pub(crate) fn rate_limited(retry_after_secs: u32, id: Option<&Value>) -> Response {
    let err = RpcError::new(
        RATE_LIMITED,
        format!("Too many requests; retry after {retry_after_secs} seconds"),
    );
    err.response(id, 429)
        .header("retry-after", retry_after_secs.to_string())
}

/// The host refused the caller: the error, its HTTP status and the
/// `WWW-Authenticate` challenge of a 401.
pub(crate) struct Denied {
    /// [`UNAUTHORIZED`] or [`FORBIDDEN`], with its message.
    pub error: RpcError,
    /// 401 or 403.
    pub status: u16,
    /// The challenge of a 401.
    pub challenge: Option<String>,
}

impl Denied {
    /// The response for request `id`, with the challenge when there is one.
    pub fn response(self, id: Option<&Value>) -> Response {
        let res = self.error.response(id, self.status);
        match self.challenge {
            Some(c) => res.header("www-authenticate", c),
            None => res,
        }
    }
}

/// [`Admission::Unauthorized`] or [`Admission::Forbidden`] as an error;
/// `None` for the others.
pub(crate) fn denied(admission: &Admission) -> Option<Denied> {
    match admission {
        Admission::Unauthorized { challenge } => Some(needs_credential(
            "A valid credential is required",
            challenge.clone(),
        )),
        Admission::Forbidden => Some(Denied {
            error: RpcError::new(FORBIDDEN, "This credential may not call this"),
            status: 403,
            challenge: None,
        }),
        _ => None,
    }
}

/// A 401 with this message and challenge (a token tool called without a
/// credential, or a credential that is not valid).
pub(crate) fn needs_credential(message: &str, challenge: String) -> Denied {
    Denied {
        error: RpcError::new(UNAUTHORIZED, message),
        status: 401,
        challenge: Some(challenge),
    }
}
