//! The mail adapter: renders the sign-in email and sends the request that
//! `mail-delivery` prepared with the Worker's `fetch`.

use mail_delivery::{DeliveryOutcome, MAX_RESPONSE_BYTES, MailTransport, Message, UnknownReason};
use passwordless_email::{Branding, SignIn};
use worker::js_sys::Uint8Array;
use worker::{Fetch, Headers, Method, Request, RequestInit, RequestRedirect};

/// The accent colour of the email button (six hex digits).
const ACCENT: &str = "1f5fbf";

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

/// Builds the message. With a code, `passwordless-email` renders it.
/// Without one, this Worker renders a short link-only text: the crate has
/// no link-only template (ticket 05 outcome).
fn message(mail: &SignInMail<'_>) -> Option<Message> {
    let id = format!("sign-in:{}", mail.identifier);
    match mail.code {
        Some(code) => {
            let email = passwordless_email::render(SignIn {
                brand: Branding {
                    name: mail.brand,
                    accent: ACCENT,
                },
                origin: mail.origin,
                url: mail.link,
                code,
                expires_seconds: mail.expires_seconds,
            })
            .ok()?;
            Message::new(
                id,
                mail.recipient,
                email.subject,
                email.text,
                Some(email.html),
            )
            .ok()
        }
        None => {
            let minutes = mail.expires_seconds / 60;
            let text = format!(
                "Sign in to {}\n\nUse this link to sign in. It opens a confirmation page; \
                 confirm there to finish. This email has no code: use the link.\n\n{}\n\n\
                 The link works once and expires within {minutes} minutes of your request.\n\n\
                 If you did not ask to sign in, you can ignore this email.\n",
                mail.brand, mail.link
            );
            let subject = format!("Sign in to {}", mail.brand);
            Message::new(id, mail.recipient, subject, text, None).ok()
        }
    }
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

/// The adapter of the mail-delivery README ("Cloudflare Worker"): one
/// `POST`, no redirect (a redirect must never carry the token elsewhere),
/// and a bounded answer.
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
    let Ok(mut response) = Fetch::Request(outgoing).send().await else {
        return Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::Network,
        });
    };
    let length = response
        .headers()
        .get("content-length")?
        .and_then(|value| value.parse::<u64>().ok());
    if length.is_some_and(|n| n > MAX_RESPONSE_BYTES as u64) {
        return Ok(request.classify(response.status_code(), length, &[]));
    }
    let body = response.bytes().await.unwrap_or_default();
    Ok(request.classify(response.status_code(), length, &body))
}
