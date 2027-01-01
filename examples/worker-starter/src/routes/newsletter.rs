//! `GET /newsletter` and `POST /newsletter`: the subscribe form of
//! `forms` (name, email, the consent box), the minute limits of
//! `rate-limit` per client and per network, the daily limits of
//! `forms::sql::record` (one D1 batch), and the subscribe of `newsletter`
//! (one guarded D1 statement) (newsletter README, "Use it in
//! a Worker with D1", step 4). The visitor sees
//! `newsletter::SUBSCRIBE_ANSWER` in every case but a storage failure, and
//! the confirmation email is built and sent after the answer
//! (`wait_until`), so neither the text nor the time of the answer tells
//! who is on the list.

use super::Ctx;
use super::newsletter_confirm::CONSENT_TEXT;
use super::newsletter_mail::send_confirmation;
use crate::http::{header, page};
use crate::limits::{NEWSLETTER_MINUTE, NEWSLETTER_NETWORK_MINUTE};
use crate::{form_store, newsletter_pages, newsletter_store};
use forms::sql::{DailyLimits, SendDecision};
use forms::{Accepted, Entry, Field, Form, Page, Refusal, RequestHeaders, StampPolicy};
use newsletter::Subscription;
use newsletter::sql::{self, ConfirmPolicy, SubscribeDecision};
use rate_limit::{ClientKey, NetworkKey, check_client, check_network};
use worker::{Request, Response, Result};
use worker_host::limits::Bindings;
use worker_host::{client_address, now};

/// The one list of this Worker.
pub const LIST: &str = "news";
/// How long a confirmation link works: the email and the confirm use it.
pub const POLICY: ConfirmPolicy = ConfirmPolicy::DEFAULT;
/// Where the form is, in the `source` column: a constant, never a form
/// value.
const SOURCE: &str = "newsletter-page";

/// The daily limits of the subscribe, in the last 24 hours: 20 for one
/// client, because a classroom or an office shares one IPv4 address; 40
/// for one network (the IPv6 /48, or the IPv4 address); 200 in all, which
/// bounds the confirmation emails and the D1 rows of one day. An app that
/// expects more subscribes sets higher numbers. Each stamp of the form
/// counts once: a second `POST` of one page is "already sent".
const DAILY: DailyLimits = match DailyLimits::new(20, 40, 200) {
    Ok(limits) => limits,
    Err(_) => panic!("the daily limits of the newsletter form are not valid"),
};

/// The newsletter form: one definition for the checks and the HTML. The
/// box has the sentence of the confirm page; it is required and never
/// checked on a new page.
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
/// The name passed `forms`, but not the display rule of `newsletter`.
pub const NAME: &str = "Your name has a character that an email cannot show. \
Change the name, or leave it empty.";
const REFUSED: &str = "Your request was not saved. Fill in this form, then send it from this page.";
const NOT_SAVED: &str = "Your request was not saved. Check it, then send it again.";
const MINUTE: &str = "Your request was not saved: too many requests came from your connection \
in the last minute. Wait one minute, then send it again.";
const ALREADY: &str = "This form was already sent once, so it was not saved again. If you did \
not see the answer \"Check your email\", send it again with the form below.";
const LIMIT: &str = "Your request was not saved: this form has received too many requests in \
the last 24 hours. Try again tomorrow.";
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

/// Checks the form in the order of the layers, subscribes, answers, and
/// sends the confirmation email after the answer.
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
    let address = client_address(req);
    let counter = Bindings::new(&ctx.env);
    let client = ClientKey::from_address(address.as_deref());
    let network = NetworkKey::from_address(address.as_deref());
    let limited = match check_client(&counter, &NEWSLETTER_MINUTE, &client).await {
        Ok(()) => check_network(&counter, &NEWSLETTER_NETWORK_MINUTE, &network).await,
        Err(refusal) => Err(refusal),
    };
    if let Err(refusal) = limited {
        return over_limit(ctx, counter.failed(), refusal.retry_after_secs());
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
    let subscription = match Subscription::new(
        LIST,
        values.get("email").unwrap_or_default(),
        values.get("name").filter(|name| !name.is_empty()),
        SOURCE,
    ) {
        Ok(subscription) if values.checked("consent") => subscription,
        Err(newsletter::Error::InvalidName) => {
            let status = format!("Your request is not saved. {NAME}");
            return render(ctx, 422, Some(&status), &entry);
        }
        _ => return render(ctx, 422, Some(INVALID), &entry),
    };
    // The daily limits, after every check of the input and directly before
    // the subscribe. The record never sees the state of the address, so its
    // answer cannot tell who is on the list.
    let record = forms::sql::record(
        &config.forms,
        &accepted,
        client.as_str(),
        network.as_str(),
        DAILY,
        now(),
    )
    .map_err(|e| e.to_string())?;
    match form_store::record(&ctx.db, &record).await {
        SendDecision::Send => {}
        SendDecision::AlreadySent => return render(ctx, 409, Some(ALREADY), &entry),
        SendDecision::LimitReached => return render(ctx, 429, Some(LIMIT), &entry),
        SendDecision::Unavailable => {
            worker::console_error!("newsletter limit: storage failed");
            return render(ctx, 503, Some(UNAVAILABLE), &entry);
        }
    }
    let subscribe = sql::subscribe(&config.newsletter, &subscription, now())
        .map_err(|e| worker::Error::from(e.to_string()))?;
    // The one D1 statement. Everything that depends on its result for this
    // address runs after the answer.
    match newsletter_store::subscribe(&ctx.db, subscribe).await {
        SubscribeDecision::SendConfirmation(token) => {
            send_confirmation(ctx, subscription.address().to_owned(), token);
        }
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

/// The answer of a reached minute limit, or 503 when the counter failed.
fn over_limit(ctx: &Ctx, counter_failed: bool, retry_after: u32) -> Result<Response> {
    let brand = &ctx.config.brand;
    if counter_failed {
        return page(
            503,
            crate::pages::notice(brand, "Not saved", UNAVAILABLE),
            None,
        );
    }
    let mut response = page(429, crate::pages::notice(brand, "Not saved", MINUTE), None)?;
    response
        .headers_mut()
        .set("Retry-After", &retry_after.to_string())?;
    Ok(response)
}

/// The page of a refusal of `forms`. None of them stored anything.
fn refused(ctx: &Ctx, refusal: Refusal) -> Result<Response> {
    let code = refusal.status();
    match refusal {
        Refusal::TooFast(entry) => render(ctx, code, Some(TOO_FAST), &entry),
        Refusal::TooOld(entry) => render(ctx, code, Some(TOO_OLD), &entry),
        Refusal::Invalid(entry) => render(ctx, code, Some(INVALID), &entry),
        // A password manager can fill the trap, and a page can outlive the
        // key: the values come back with a new stamp and an empty trap.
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
