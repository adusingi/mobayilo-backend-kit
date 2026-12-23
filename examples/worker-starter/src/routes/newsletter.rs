//! `GET /newsletter` and `POST /newsletter`: the subscribe form of
//! `forms` (name, email, the consent box), the minute limits of
//! `rate-limit` per client and per network, the subscribe of `newsletter`
//! (one guarded D1 statement), and the confirmation email of
//! `mail-delivery` (newsletter README, "Use it in a Worker with D1",
//! steps 4 and 5). The visitor sees `newsletter::SUBSCRIBE_ANSWER` in every
//! case but a storage failure, so the page never tells who is on the list.

use super::{Ctx, now};
use crate::config::{encode_hex, random_bytes};
use crate::http::{header, page};
use crate::limits::{Bindings, NEWSLETTER_MINUTE, NEWSLETTER_NETWORK_MINUTE};
use crate::mail::{ACCENT, send_message};
use crate::{newsletter_pages, newsletter_store};
use forms::{Accepted, Entry, Field, Form, Page, Refusal, RequestHeaders, StampPolicy};
use mail_delivery::{DeliveryOutcome, Message};
use newsletter::sql::{self, ConfirmPolicy, SubscribeDecision};
use newsletter::{Branding, ConfirmToken, Confirmation, ENGLISH, Subscription};
use rate_limit::{ClientKey, NetworkKey, check_client};
use worker::{Request, Response, Result};

/// The one list of this Worker.
pub const LIST: &str = "news";
/// How long a confirmation link works: the email and the confirm use it.
pub const POLICY: ConfirmPolicy = ConfirmPolicy::DEFAULT;
/// The text of the consent box. Change [`CONSENT_VERSION`] with it: the
/// table keeps the version that the person saw, not the text.
const CONSENT_TEXT: &str = "I want to get the newsletter by email. \
I can unsubscribe at any time with the link in each email.";
/// The version of [`CONSENT_TEXT`].
const CONSENT_VERSION: &str = "2026-12-v1";
/// Where the form is, in the `source` column.
const SOURCE: &str = "newsletter-page";

/// The newsletter form: one definition for the checks and the HTML. The
/// box is required and never checked on a new page.
pub const NEWSLETTER: Form = Form::new(
    "newsletter",
    &[
        Field::line("name", "Your name")
            .chars(1, newsletter::MAX_NAME_CHARS as u32)
            .autocomplete("name"),
        Field::email("email", "Your email address").required(),
        Field::checkbox("consent", CONSENT_TEXT).required(),
    ],
);

/// The page texts. None of them says that an email was sent.
const TOO_FAST: &str = "Your request is not saved yet. Check it, then send it again.";
const TOO_OLD: &str =
    "This page was open for a long time, so your request is not saved yet. Send it again.";
const INVALID: &str = "Your request is not saved. Correct the fields marked below.";
const NAME: &str = "Your request is not saved. Your name has a character that an email \
cannot show. Change the name, or leave it empty.";
const REFUSED: &str = "Your request was not saved. Fill in this form, then send it from this page.";
const NOT_SAVED: &str = "Your request was not saved. Check it, then send it again.";
const MINUTE: &str = "Your request was not saved: too many requests came from your connection \
in the last minute. Wait one minute, then send it again.";
/// The text of a storage failure (newsletter README, step 4).
const UNAVAILABLE: &str = "We could not save your request. Try again later.";

/// The form with a new stamp, `status` text above it, and the values and
/// problems of `entry`.
fn render(ctx: &Ctx, code: u16, status: Option<&str>, entry: &Entry) -> Result<Response> {
    let config = &ctx.config;
    let stamp = config
        .forms
        .stamp(&NEWSLETTER, now())
        .map_err(|e| e.to_string())?;
    let form = NEWSLETTER.html(
        &Page {
            action: "/newsletter",
            class_prefix: "news-",
            submit: "Subscribe",
            stamp: &stamp,
            turnstile_site_key: None,
        },
        entry,
    );
    page(
        code,
        newsletter_pages::form(&config.brand, status, &form),
        None,
    )
}

/// The empty form; the box is not checked.
pub fn get(ctx: &Ctx) -> Result<Response> {
    render(ctx, 200, None, &Entry::new(&NEWSLETTER))
}

/// Checks the form in the order of the layers, subscribes, and sends the
/// confirmation email.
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
    if let Err(refusal) = forms::check_request(&NEWSLETTER, &headers, &config.origin) {
        return refused(ctx, refusal);
    }
    // The minute limits come before the body is read and before any D1 row.
    let address = header(req, "cf-connecting-ip");
    let counter = Bindings::new(&ctx.env);
    let client = ClientKey::from_address(address.as_deref());
    let limited = check_client(&counter, &NEWSLETTER_MINUTE, &client)
        .await
        .is_err()
        || counter
            .network_refused(
                &NEWSLETTER_NETWORK_MINUTE,
                &NetworkKey::from_address(address.as_deref()),
            )
            .await;
    if limited {
        return over_limit(ctx, counter.failed());
    }
    let body = req.bytes().await.unwrap_or_default();
    let accepted = match NEWSLETTER.receive(&config.forms, &body, now(), StampPolicy::DEFAULT) {
        Ok(Ok(accepted)) => accepted,
        Ok(Err(refusal)) => return refused(ctx, refusal),
        Err(_) => return Err("clock is not unix seconds".into()),
    };
    let entry = entry_of(&accepted);
    // Nothing is stored when no email can go out.
    if !config.mail.is_configured() {
        worker::console_error!("newsletter: no mail provider");
        return render(ctx, 503, Some(UNAVAILABLE), &entry);
    }
    let values = accepted.values();
    let name = values.get("name").filter(|name| !name.is_empty());
    let subscription = match Subscription::new(
        LIST,
        values.get("email").unwrap_or_default(),
        name,
        CONSENT_VERSION,
        SOURCE,
    ) {
        Ok(subscription) if values.checked("consent") => subscription,
        Err(newsletter::Error::InvalidName) => return render(ctx, 422, Some(NAME), &entry),
        _ => return render(ctx, 422, Some(INVALID), &entry),
    };
    let subscribe = sql::subscribe(&config.newsletter, &subscription, now())
        .map_err(|e| worker::Error::from(e.to_string()))?;
    match newsletter_store::subscribe(&ctx.db, subscribe).await {
        SubscribeDecision::SendConfirmation(token) => send(ctx, &subscription, &token).await,
        SubscribeDecision::NothingToSend => {}
        SubscribeDecision::Unavailable => {
            worker::console_error!("newsletter: storage failed");
            return render(ctx, 503, Some(UNAVAILABLE), &entry);
        }
    }
    page(
        200,
        newsletter_pages::answered(&config.brand, POLICY.valid_days()),
        None,
    )
}

/// Sends the confirmation email. A failure changes nothing for the visitor
/// (newsletter README, "Risks you accept", 4): the log says it, without the
/// address, and the visitor can try again after 10 minutes.
async fn send(ctx: &Ctx, subscription: &Subscription, token: &ConfirmToken) {
    let Some(message) = confirmation(ctx, subscription, token) else {
        worker::console_error!("newsletter: confirmation email could not be built");
        return;
    };
    match send_message(&ctx.config.mail, &message).await {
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
/// `mail-delivery`, to the address as the table stores it.
fn confirmation(ctx: &Ctx, subscription: &Subscription, token: &ConfirmToken) -> Option<Message> {
    let config = &ctx.config;
    let page_url = format!("{}/newsletter/confirm", config.origin);
    let email = newsletter::confirmation_email(&Confirmation {
        brand: Branding {
            name: &config.brand,
            accent: ACCENT,
        },
        origin: &config.origin,
        page_url: &page_url,
        token,
        policy: POLICY,
        texts: &ENGLISH,
    })
    .ok()?;
    let id = format!("newsletter:{}", encode_hex(&random_bytes().ok()?[..16]));
    Message::new(
        id,
        subscription.address(),
        email.subject,
        email.text,
        Some(email.html),
    )
    .ok()
}

/// The answer of a reached minute limit, or 503 when the counter failed.
fn over_limit(ctx: &Ctx, counter_failed: bool) -> Result<Response> {
    let brand = &ctx.config.brand;
    if counter_failed {
        return page(
            503,
            crate::pages::notice(brand, "Not saved", UNAVAILABLE),
            None,
        );
    }
    let mut response = page(429, crate::pages::notice(brand, "Not saved", MINUTE), None)?;
    let wait = NEWSLETTER_MINUTE.period().seconds().to_string();
    response.headers_mut().set("Retry-After", &wait)?;
    Ok(response)
}

/// The page of a refusal of `forms`. None of them stored anything.
fn refused(ctx: &Ctx, refusal: Refusal) -> Result<Response> {
    let code = refusal.status();
    match refusal {
        Refusal::TooFast(entry) => render(ctx, code, Some(TOO_FAST), &entry),
        Refusal::TooOld(entry) => render(ctx, code, Some(TOO_OLD), &entry),
        Refusal::Invalid(entry) => render(ctx, code, Some(INVALID), &entry),
        Refusal::Trap(entry) | Refusal::BadStamp(entry) => {
            render(ctx, code, Some(NOT_SAVED), &entry)
        }
        Refusal::CrossSite | Refusal::TooLarge | Refusal::Malformed => {
            render(ctx, code, Some(REFUSED), &Entry::new(&NEWSLETTER))
        }
    }
}

/// The checked values as an entry, to show them again; the box as the
/// person chose it.
fn entry_of(accepted: &Accepted) -> Entry {
    let mut entry = Entry::new(&NEWSLETTER);
    let values = accepted.values();
    entry.set("name", values.get("name").unwrap_or(""));
    entry.set("email", values.get("email").unwrap_or(""));
    if values.checked("consent") {
        entry.set("consent", forms::CHECKBOX_VALUE);
    }
    entry
}
