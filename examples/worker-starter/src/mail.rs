//! The mail adapter: renders the sign-in email and sends the request that
//! `mail-delivery` prepared with the Worker's `fetch`.

use mail_delivery::{DeliveryOutcome, MAX_RESPONSE_BYTES, MailTransport, Message, UnknownReason};
use passwordless_email::{Branding, LinkOnly, SignIn};
use worker::js_sys::Uint8Array;
use worker::{AbortSignal, Fetch, Headers, Method, Request, RequestInit, RequestRedirect};

/// The time limit of one send, for the request and the answer body
/// together. A send in `wait_until` must end before the 30 seconds that a
/// Worker has after its answer, so that its log line is written.
pub const SEND_LIMIT_MS: u32 = 10_000;

/// The accent colour of the email buttons (six hex digits).
pub const ACCENT: &str = "1f5fbf";

/// What one sign-in email says.
pub struct SignInMail<'a> {
    /// The challenge id: the message id is `sign-in:<id>`.
    pub identifier: &'a str,
    /// The checked recipient address.
    pub recipient: &'a str,
    /// The brand name.
    pub brand: &'a str,
    /// The site's origin.
    pub origin: &'a str,
    /// The full sign-in link. A bearer credential: never log it.
    pub link: &'a str,
    /// The six-digit code, or `None` for a link-only email.
    pub code: Option<&'a str>,
    /// Seconds from the request to the expiry.
    pub expires_seconds: u32,
}

/// Whether `address` is a recipient that `mail-delivery` accepts, checked
/// with the crate's own rule before anything is stored.
pub fn valid_recipient(address: &str) -> bool {
    Message::new("sign-in:check", address, "check", "check", None).is_ok()
}

/// Builds the message with `passwordless-email`: the email with a code, or
/// the link-only email when the challenge has no code.
fn message(mail: &SignInMail<'_>) -> Option<Message> {
    let brand = Branding {
        name: mail.brand,
        accent: ACCENT,
    };
    let (origin, url, expires_seconds) = (mail.origin, mail.link, mail.expires_seconds);
    let email = match mail.code {
        Some(code) => passwordless_email::render(SignIn {
            brand,
            origin,
            url,
            code,
            expires_seconds,
        }),
        None => passwordless_email::render_link_only(LinkOnly {
            brand,
            origin,
            url,
            expires_seconds,
        }),
    }
    .ok()?;
    let id = format!("sign-in:{}", mail.identifier);
    Message::new(
        id,
        mail.recipient,
        email.subject,
        email.text,
        Some(email.html),
    )
    .ok()
}

/// Renders and sends one sign-in email. A message that cannot be built is
/// `Unknown(Network)`: nothing was sent, and the caller shows an error.
pub async fn send_sign_in(transport: &MailTransport, mail: &SignInMail<'_>) -> DeliveryOutcome {
    let unknown = DeliveryOutcome::Unknown {
        reason: UnknownReason::Network,
    };
    match message(mail) {
        Some(message) => send(transport, &message).await.unwrap_or(unknown),
        None => unknown,
    }
}

/// Sends one message that the caller built (the contact form). A request
/// that cannot be prepared is `Unknown(Network)`: nothing was sent.
pub async fn send_message(transport: &MailTransport, message: &Message) -> DeliveryOutcome {
    send(transport, message)
        .await
        .unwrap_or(DeliveryOutcome::Unknown {
            reason: UnknownReason::Network,
        })
}

/// The adapter of the mail-delivery README ("Cloudflare Worker"): one
/// `POST`, no redirect (a redirect must never carry the token elsewhere),
/// a bounded answer, and a time limit of [`SEND_LIMIT_MS`] for the request
/// and the body together. A send that the limit stops is
/// `Unknown(Timeout)`, with one log line: the provider may still have
/// accepted it.
async fn send(transport: &MailTransport, message: &Message) -> worker::Result<DeliveryOutcome> {
    let request = transport.prepare(message).map_err(|e| e.to_string())?;
    let headers = Headers::new();
    for (name, value) in request.headers() {
        headers.set(name, value)?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Manual)
        .with_body(Some(Uint8Array::from(request.body()).into()));
    let outgoing = Request::new_with_init(request.endpoint(), &init)?;
    let signal = AbortSignal::from(worker::web_sys::AbortSignal::timeout_with_u32(
        SEND_LIMIT_MS,
    ));
    let stopped = |signal: &AbortSignal| {
        let reason = if signal.aborted() {
            worker::console_error!("mail: the send was stopped after {} ms", SEND_LIMIT_MS);
            UnknownReason::Timeout
        } else {
            UnknownReason::Network
        };
        Ok(DeliveryOutcome::Unknown { reason })
    };
    let Ok(mut response) = Fetch::Request(outgoing).send_with_signal(&signal).await else {
        return stopped(&signal);
    };
    let length = response
        .headers()
        .get("content-length")?
        .and_then(|value| value.parse::<u64>().ok());
    if length.is_some_and(|n| n > MAX_RESPONSE_BYTES as u64) {
        return Ok(request.classify(response.status_code(), length, &[]));
    }
    let Ok(body) = response.bytes().await else {
        return stopped(&signal);
    };
    Ok(request.classify(response.status_code(), length, &body))
}
