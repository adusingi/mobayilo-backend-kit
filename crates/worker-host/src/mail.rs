//! Sends one email that `mail-delivery` prepared, with the `fetch` of the
//! Worker.

use crate::body;
use mail_delivery::{DeliveryOutcome, MAX_RESPONSE_BYTES, PreparedRequest, UnknownReason};
use worker::js_sys::Uint8Array;
use worker::{AbortSignal, Fetch, Headers, Method, Request, RequestInit, RequestRedirect};

/// The time limit of one send, for the request and the answer together. The
/// `fetch` of a Worker has none. A send in `wait_until` must end before the
/// 30 seconds that a Worker has after its answer, so that its log line is
/// written.
pub const SEND_LIMIT_MS: u32 = 10_000;

const NETWORK: DeliveryOutcome = DeliveryOutcome::Unknown {
    reason: UnknownReason::Network,
};

/// Sends `request` one time. `Accepted`: the provider took the message.
/// `Rejected`: it was not sent. `Unknown`: it can be sent or not, so never
/// send it again by yourself; a send that the time limit stopped is
/// `Unknown(Timeout)`, with one log line.
///
/// A redirect is not followed, because it would carry the token to another
/// address. At most `MAX_RESPONSE_BYTES` and one byte of the answer are read.
pub async fn send(request: &PreparedRequest) -> DeliveryOutcome {
    let Ok(outgoing) = outgoing(request) else {
        return NETWORK;
    };
    let signal = AbortSignal::from(worker::web_sys::AbortSignal::timeout_with_u32(
        SEND_LIMIT_MS,
    ));
    let outcome = exchange(request, outgoing, &signal).await;
    // The limit can also cut the answer, so that it looks like a bad one.
    if matches!(outcome, DeliveryOutcome::Unknown { .. }) && signal.aborted() {
        worker::console_error!("mail: the send was stopped after {} ms", SEND_LIMIT_MS);
        return DeliveryOutcome::Unknown {
            reason: UnknownReason::Timeout,
        };
    }
    outcome
}

fn outgoing(request: &PreparedRequest) -> worker::Result<Request> {
    let headers = Headers::new();
    for (name, value) in request.headers() {
        headers.set(name, value)?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Manual)
        .with_body(Some(Uint8Array::from(request.body()).into()));
    Request::new_with_init(request.endpoint(), &init)
}

async fn exchange(
    request: &PreparedRequest,
    outgoing: Request,
    signal: &AbortSignal,
) -> DeliveryOutcome {
    let Ok(mut response) = Fetch::Request(outgoing).send_with_signal(signal).await else {
        return NETWORK;
    };
    let status = response.status_code();
    // An answer without a body gives no stream; its status still counts.
    let body = match response.stream() {
        Ok(chunks) => body::read(chunks, MAX_RESPONSE_BYTES).await,
        Err(_) => Ok(Vec::new()),
    };
    match body {
        Ok(body) => request.classify(status, None, &body),
        // The part that is missing may hide an acceptance.
        Err(_) => NETWORK,
    }
}
