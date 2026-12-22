//! `GET /contact` and `POST /contact`: a contact form with every layer of
//! `forms` except Turnstile (forms README, "Use it in a Worker with D1").
//! Every answer says what happened: "sent" only after the provider
//! accepted the message, never when nothing was sent.

use super::{Ctx, now};
use crate::config::{encode_hex, random_bytes};
use crate::http::{header, page};
use crate::mail::send_message;
use crate::{contact_store, pages};
use forms::sql::{self, DailyLimits, SendDecision};
use forms::{Accepted, Entry, Field, Form, Page, Refusal, RequestHeaders, StampPolicy};
use mail_delivery::{DeliveryOutcome, Message, clean_display_text};
use rate_limit::{ClientKey, NetworkKey};
use worker::{Request, Response, Result};

/// The contact form: one definition for the checks and the HTML.
pub const CONTACT: Form = Form::new(
    "contact",
    &[
        Field::line("name", "Your name")
            .required()
            .chars(2, 80)
            .autocomplete("name"),
        Field::email("email", "Your email address")
            .required()
            .hint("We answer to this address."),
        Field::text("message", "Message")
            .required()
            .chars(10, 3_000)
            .hint("10 to 3000 characters, at most 2 links."),
    ],
);

/// The page texts. Each one says whether the message was sent.
const SENT: &str = "Thank you. Your message was sent.";
const TOO_FAST: &str = "Your message is not sent yet. Check it, then send it again.";
const TOO_OLD: &str =
    "This page was open for a long time, so your message is not sent yet. Send it again.";
const INVALID: &str = "Your message is not sent. Correct the fields marked below.";
const REFUSED: &str =
    "Your message was not sent. Write it in this form, then send it from this page.";
const ALREADY: &str = "This form was already sent once, so it was not sent again. \
If you did not see \"Your message was sent\", send it again with the form below.";
const LIMIT: &str = "Your message was not sent: this site has received too many messages \
from your network today. Try again tomorrow.";
const UNAVAILABLE: &str = "Your message was not sent. Try again in a few minutes.";
const UNKNOWN: &str = "We could not confirm that your message was sent. \
If you send it again, we can get it twice.";

/// The form with a new stamp, `status` text above it, and the values and
/// problems of `entry`.
fn render(ctx: &Ctx, code: u16, status: Option<&str>, entry: &Entry) -> Result<Response> {
    let config = &ctx.config;
    let stamp = config
        .forms
        .stamp(&CONTACT, now())
        .map_err(|e| e.to_string())?;
    let form = CONTACT.html(
        &Page {
            action: "/contact",
            class_prefix: "contact-",
            submit: "Send the message",
            stamp: &stamp,
            turnstile_site_key: None,
        },
        entry,
    );
    page(code, pages::contact(&config.brand, status, &form), None)
}

/// The empty form.
pub fn get(ctx: &Ctx) -> Result<Response> {
    render(ctx, 200, None, &Entry::new(&CONTACT))
}

/// Checks the form in the order of the layers, records it, and sends it.
pub async fn post(ctx: &Ctx, req: &mut Request) -> Result<Response> {
    let config = &ctx.config;
    let (site, origin, length) = (
        header(req, "sec-fetch-site"),
        header(req, "origin"),
        header(req, "content-length"),
    );
    let headers = RequestHeaders {
        sec_fetch_site: site.as_deref(),
        origin: origin.as_deref(),
        content_length: length.as_deref(),
    };
    if let Err(refusal) = forms::check_request(&CONTACT, &headers, &config.origin) {
        return refused(ctx, refusal);
    }
    let body = req.bytes().await.unwrap_or_default();
    let accepted = match CONTACT.receive(&config.forms, &body, now(), StampPolicy::DEFAULT) {
        Ok(Ok(accepted)) => accepted,
        Ok(Err(refusal)) => return refused(ctx, refusal),
        Err(_) => return Err("clock is not unix seconds".into()),
    };
    let entry = entry_of(&accepted);
    // Nothing is counted before the message can go out.
    let message = config
        .contact_inbox
        .as_deref()
        .filter(|_| config.mail.is_configured())
        .and_then(|inbox| message(&accepted, inbox))
        .filter(|message| config.mail.prepare(message).is_ok());
    let Some(message) = message else {
        return render(ctx, 503, Some(UNAVAILABLE), &entry);
    };
    let address = header(req, "cf-connecting-ip");
    let client = ClientKey::from_address(address.as_deref());
    let network = NetworkKey::from_address(address.as_deref());
    let record = sql::record(
        &config.forms,
        &accepted,
        client.as_str(),
        network.as_str(),
        DailyLimits::DEFAULT,
        now(),
    )
    .map_err(|e| e.to_string())?;
    match contact_store::record(&ctx.db, &record).await {
        SendDecision::Send => {}
        SendDecision::AlreadySent => return render(ctx, 409, Some(ALREADY), &entry),
        SendDecision::LimitReached => return render(ctx, 429, Some(LIMIT), &entry),
        SendDecision::Unavailable => {
            worker::console_error!("contact limit: storage failed");
            return render(ctx, 503, Some(UNAVAILABLE), &entry);
        }
    }
    match send_message(&config.mail, &message).await {
        DeliveryOutcome::Accepted { .. } => page(
            200,
            pages::notice(&config.brand, "Message sent", SENT),
            None,
        ),
        DeliveryOutcome::Rejected { .. } => render(ctx, 503, Some(UNAVAILABLE), &entry),
        DeliveryOutcome::Unknown { .. } => render(ctx, 503, Some(UNKNOWN), &entry),
    }
}

/// The page of a refusal of `forms`. None of them sent anything.
fn refused(ctx: &Ctx, refusal: Refusal) -> Result<Response> {
    let code = refusal.status();
    match refusal {
        Refusal::TooFast(entry) => render(ctx, code, Some(TOO_FAST), &entry),
        Refusal::TooOld(entry) => render(ctx, code, Some(TOO_OLD), &entry),
        Refusal::Invalid(entry) => render(ctx, code, Some(INVALID), &entry),
        Refusal::CrossSite
        | Refusal::TooLarge
        | Refusal::Malformed
        | Refusal::Trap
        | Refusal::BadStamp => render(ctx, code, Some(REFUSED), &Entry::new(&CONTACT)),
    }
}

/// The checked values as an entry, to show them again.
fn entry_of(accepted: &Accepted) -> Entry {
    let mut entry = Entry::new(&CONTACT);
    for field in CONTACT.fields() {
        entry.set(field.name, accepted.values().get(field.name).unwrap_or(""));
    }
    entry
}

/// The message to `inbox`, with the visitor's address as reply-to. The
/// name in the subject passes the display rule of `mail-delivery`.
fn message(accepted: &Accepted, inbox: &str) -> Option<Message> {
    let values = accepted.values();
    let (name, email, text) = (
        values.get("name")?,
        values.get("email")?,
        values.get("message")?,
    );
    let shown = clean_display_text(name, 80);
    let shown = if shown.is_empty() {
        "a visitor"
    } else {
        &shown
    };
    let id = format!("contact:{}", encode_hex(&random_bytes().ok()?[..16]));
    let body = format!("Name: {name}\nEmail: {email}\n\n{text}\n");
    Message::new(id, inbox, format!("Contact form: {shown}"), body, None)
        .and_then(|message| message.with_reply_to(email))
        .ok()
}
