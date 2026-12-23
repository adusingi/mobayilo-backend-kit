//! The confirmation email of the newsletter (newsletter README, step 5),
//! built and sent AFTER the answer of the subscribe, in `wait_until`. If
//! the page waited for the email, a slow answer would tell a stranger
//! "this address is not confirmed yet" (review 24, M3). A failed build or
//! send is one log line without the address and without the token; the
//! visitor can try again after 10 minutes (newsletter README, "Risks you
//! accept", 4).

use super::Ctx;
use super::newsletter::POLICY;
use crate::config::{encode_hex, random_bytes};
use crate::mail::{ACCENT, send_message};
use mail_delivery::{DeliveryOutcome, MailTransport, Message};
use newsletter::{Branding, ConfirmToken, Confirmation, ENGLISH};

/// What the email needs, owned, so that it outlives the request.
struct Outgoing {
    mail: MailTransport,
    brand: String,
    origin: String,
    address: String,
    token: ConfirmToken,
}

/// Builds and sends the confirmation email to `address` after the answer.
/// It returns at once; the Worker keeps running until the send ends.
pub fn send_confirmation(ctx: &Ctx, address: String, token: ConfirmToken) {
    let outgoing = Outgoing {
        mail: ctx.config.mail.clone(),
        brand: ctx.config.brand.clone(),
        origin: ctx.config.origin.clone(),
        address,
        token,
    };
    ctx.worker.wait_until(async move { send(outgoing).await });
}

async fn send(outgoing: Outgoing) {
    let Some(message) = build(&outgoing) else {
        worker::console_error!("newsletter: confirmation email could not be built");
        return;
    };
    match send_message(&outgoing.mail, &message).await {
        DeliveryOutcome::Accepted { .. } => {}
        DeliveryOutcome::Rejected { .. } => {
            worker::console_error!("newsletter: confirmation email not sent (rejected)");
        }
        DeliveryOutcome::Unknown { .. } => {
            worker::console_error!("newsletter: confirmation email not sent (unknown)");
        }
    }
}

/// The confirmation email of `newsletter` as one message of
/// `mail-delivery`, to the address of the newest subscribe.
fn build(outgoing: &Outgoing) -> Option<Message> {
    let page_url = format!("{}/newsletter/confirm", outgoing.origin);
    let email = newsletter::confirmation_email(&Confirmation {
        brand: Branding {
            name: &outgoing.brand,
            accent: ACCENT,
        },
        origin: &outgoing.origin,
        page_url: &page_url,
        token: &outgoing.token,
        policy: POLICY,
        texts: &ENGLISH,
    })
    .ok()?;
    let id = format!("newsletter:{}", encode_hex(&random_bytes().ok()?[..16]));
    Message::new(
        id,
        &outgoing.address,
        email.subject,
        email.text,
        Some(email.html),
    )
    .ok()
}
