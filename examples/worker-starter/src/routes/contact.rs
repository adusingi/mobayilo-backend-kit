//! `GET /contact` and `POST /contact`: a contact form with every layer of
//! `forms` except Turnstile (forms README, "Use it in a Worker with D1"),
//! behind a minute limit of `rate-limit`. Every answer says what
//! happened: "sent" only after the provider accepted the message, never
//! when nothing was sent.

use super::Ctx;
use super::contact_mail::message;
use crate::http::{header, page};
use crate::limits::CONTACT_MINUTE;
use crate::mail::send_message;
use crate::{form_store, pages};
use forms::sql::{self, DailyLimits, SendDecision};
use forms::{Accepted, Entry, Field, Form, Page, Refusal, RequestHeaders, StampPolicy};
use mail_delivery::DeliveryOutcome;
use rate_limit::{ClientKey, NetworkKey, check_client};
use worker::{Request, Response, Result};
use worker_host::limits::Bindings;
use worker_host::{client_address, now};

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
const LIMIT: &str = "Your message was not sent: this form has received too many messages \
in the last 24 hours. Try again later.";
const MINUTE: &str = "Your message was not sent: too many messages came from your connection \
in the last minute. Go back, wait one minute, then send it again.";
const NOT_SENT: &str = "Your message was not sent. Check it, then send it again.";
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
    // The minute limit comes before the body is read and before any D1 row.
    let address = client_address(req);
    let client = ClientKey::from_address(address.as_deref());
    let counter = Bindings::new(&ctx.env);
    if let Err(refusal) = check_client(&counter, &CONTACT_MINUTE, &client).await {
        if counter.failed() {
            return page(
                503,
                pages::notice(&config.brand, "Message not sent", UNAVAILABLE),
                None,
            );
        }
        let mut response = page(
            429,
            pages::notice(&config.brand, "Message not sent", MINUTE),
            None,
        )?;
        let wait = refusal.retry_after_secs().to_string();
        response.headers_mut().set("Retry-After", &wait)?;
        return Ok(response);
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
    match form_store::record(&ctx.db, &record).await {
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
        // A password manager can fill the trap, and a page can outlive the
        // key: the values come back with a new stamp and an empty trap.
        Refusal::Trap(entry) | Refusal::BadStamp(entry) => {
            render(ctx, code, Some(NOT_SENT), &entry)
        }
        Refusal::CrossSite | Refusal::TooLarge | Refusal::Malformed => {
            render(ctx, code, Some(REFUSED), &Entry::new(&CONTACT))
        }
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
