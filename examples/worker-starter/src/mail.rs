//! Renders the sign-in email, and sends a message with `worker_host::mail`.

use mail_delivery::{DeliveryOutcome, MailTransport, Message, UnknownReason};
use passwordless_email::{Branding, LinkOnly, SignIn};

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

/// The message or its request could not be built, so nothing was sent
/// (`UnknownReason::Network`); the caller shows an error.
const NOT_BUILT: DeliveryOutcome = DeliveryOutcome::Unknown {
    reason: UnknownReason::Network,
};

/// Renders and sends one sign-in email.
pub async fn send_sign_in(transport: &MailTransport, mail: &SignInMail<'_>) -> DeliveryOutcome {
    match message(mail) {
        Some(message) => send_message(transport, &message).await,
        None => NOT_BUILT,
    }
}

/// Sends one message, with the time limit of `worker_host::mail`.
pub async fn send_message(transport: &MailTransport, message: &Message) -> DeliveryOutcome {
    match transport.prepare(message) {
        Ok(request) => worker_host::mail::send(&request).await,
        Err(_) => NOT_BUILT,
    }
}
