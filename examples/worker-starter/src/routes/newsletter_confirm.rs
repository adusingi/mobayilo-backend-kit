//! `GET /newsletter/confirm?t=…` and its button (`POST` of the same link)
//! (newsletter README, steps 6 and 7). The `GET` reads the row once and
//! changes nothing, as mail scanners open links. The page asks the person
//! who has the inbox for the name and the consent; only the `POST` writes
//! them. The name field is a small form of `forms` (same origin, trap,
//! stamp), so the Worker reads every body in one way.

use super::Ctx;
use super::newsletter::{LIST, NAME, POLICY};
use crate::http::{header, link_page};
use crate::newsletter_pages::{self, link_notice};
use crate::newsletter_store;
use forms::{Entry, Field, Form, Page, Refusal, RequestHeaders, StampPolicy};
use newsletter::sql::{self, ConfirmDecision, ConfirmPageDecision};
use newsletter::{ConfirmLink, Consent};
use worker::{Request, Response, Result};
use worker_host::{method, now};

/// The consent sentence of the confirm page. The box of the subscribe form
/// has the same sentence. Change [`CONSENT_VERSION`] with it: the table
/// keeps the version that the person confirmed, not the text.
pub const CONSENT_TEXT: &str = "I want to get the newsletter by email. \
I can unsubscribe at any time with the link in each newsletter.";
/// The version of [`CONSENT_TEXT`], written by the confirm.
const CONSENT_VERSION: &str = "2026-12-v1";
/// The hidden field with the version of the sentence that the page showed.
/// Its value is only compared with [`CONSENT_VERSION`]: the version that
/// the confirm writes is always the constant, never a form value.
const VERSION_FIELD: &str = "consent_version";

/// The form of the confirm page: one optional name, filled with the name
/// of the newest subscribe, and the version of the sentence of the page.
const CONFIRM: Form = Form::new(
    "newsletter_confirm",
    &[
        Field::line("name", "Your name")
            .chars(1, newsletter::MAX_NAME_CHARS as u32)
            .autocomplete("name")
            .hint("We use it in each newsletter. You can change it or leave it empty."),
        Field::hidden(VERSION_FIELD),
    ],
);

/// A minimum age of 0 seconds: a person who presses the button at once
/// must not be refused. The page needs no protection against a fast bot:
/// only the holder of the link can confirm.
const STAMP: StampPolicy = match StampPolicy::new(0, 86_400) {
    Ok(policy) => policy,
    Err(_) => panic!("the stamp policy of the confirm page is not valid"),
};

const BAD_LINK: &str = "This link does not work. Open the whole link from the email.";
const GONE: &str = "This link does not work any more. Subscribe again to get a new one.";
const UNAVAILABLE: &str = "We could not confirm your subscription. Try again in a few minutes.";
const AGAIN: &str = "Your subscription is not confirmed yet. Check the name, then press the \
button again.";
const CHANGED: &str = "The text of this page changed after you opened it, so your subscription \
is not confirmed yet. Read the sentence again, then press the button.";
const CROSS_SITE: &str = "Your subscription is not confirmed. Open the confirm page, then press \
the button on that page.";

/// The raw query string of the request URL, or an empty one.
fn query(req: &Request) -> Result<String> {
    Ok(req.url()?.query().unwrap_or("").to_owned())
}

fn notice(ctx: &Ctx, status: u16, title: &str, text: &str) -> Result<Response> {
    link_page(status, link_notice(&ctx.config.brand, title, text, None))
}

/// The path of the confirm page with the token that was read, and nothing
/// else from the URL.
fn path(link: &ConfirmLink) -> String {
    format!("/newsletter/confirm?t={}", link.as_hex())
}

/// A new entry with the name `name` and the current version.
fn entry_with(name: &str) -> Entry {
    let mut entry = Entry::new(&CONFIRM);
    entry.set("name", name);
    entry.set(VERSION_FIELD, CONSENT_VERSION);
    entry
}

/// Whether `version` is the version of the sentence of this Worker.
fn current(version: Option<&str>) -> bool {
    version == Some(CONSENT_VERSION)
}

/// The page again after a `POST` from a page with another sentence (or
/// without the version): the current sentence, the typed name, a new
/// stamp. Nothing was written.
fn changed(ctx: &Ctx, link: &ConfirmLink, name: &str) -> Result<Response> {
    ask(ctx, link, 409, Some(CHANGED), &entry_with(name))
}

/// The confirm page: the consent sentence, the name field with `entry`
/// (its version is the current one), a new stamp, and an optional status
/// text.
fn ask(
    ctx: &Ctx,
    link: &ConfirmLink,
    code: u16,
    status: Option<&str>,
    entry: &Entry,
) -> Result<Response> {
    let config = &ctx.config;
    let stamp = config
        .forms
        .stamp(&CONFIRM, now())
        .map_err(|e| e.to_string())?;
    let action = path(link);
    let form = CONFIRM.html(
        &Page {
            action: &action,
            class_prefix: "news-",
            submit: "Confirm my subscription",
            stamp: &stamp,
            turnstile_site_key: None,
        },
        entry,
    );
    let html = newsletter_pages::confirm(&config.brand, status, CONSENT_TEXT, &form);
    link_page(code, html)
}

/// `GET`: the one read of `sql::confirm_page`, then its decision.
pub async fn get(ctx: &Ctx, req: &Request) -> Result<Response> {
    let Ok(link) = ConfirmLink::read(&query(req)?) else {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    };
    let read = sql::confirm_page(&ctx.config.newsletter, LIST, &link, POLICY, now())
        .map_err(|e| worker::Error::from(e.to_string()))?;
    match newsletter_store::confirm_page(&ctx.db, &read).await {
        ConfirmPageDecision::Ask { name } => ask(
            ctx,
            &link,
            200,
            None,
            &entry_with(&name.unwrap_or_default()),
        ),
        ConfirmPageDecision::AlreadyConfirmed => {
            notice(ctx, 200, "Subscribed", "You are already on the list.")
        }
        ConfirmPageDecision::LinkDoesNotWork => notice(ctx, 410, "Link not valid", GONE),
        ConfirmPageDecision::Unavailable => {
            worker::console_error!("newsletter confirm page: storage failed");
            notice(ctx, 503, "Try again later", UNAVAILABLE)
        }
    }
}

/// `POST`: the button. Same origin, the form of `forms`, the name, then
/// the batch of `sql::confirm` with the version of [`CONSENT_TEXT`].
pub async fn post(ctx: &Ctx, req: &mut Request) -> Result<Response> {
    let Ok(link) = ConfirmLink::read(&query(req)?) else {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    };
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
    if let Err(refusal) = forms::check_request(&CONFIRM, &headers, &config.origin) {
        return refused(ctx, &link, refusal);
    }
    let body = req.bytes().await.unwrap_or_default();
    let accepted = match CONFIRM.receive(&config.forms, &body, now(), STAMP) {
        Ok(Ok(accepted)) => accepted,
        Ok(Err(refusal)) => return refused(ctx, &link, refusal),
        Err(_) => return Err("clock is not unix seconds".into()),
    };
    let typed = accepted.values().get("name").unwrap_or("");
    if !current(accepted.values().get(VERSION_FIELD)) {
        return changed(ctx, &link, typed);
    }
    let entry = entry_with(typed);
    let consent = match Consent::new(Some(typed).filter(|name| !name.is_empty()), CONSENT_VERSION) {
        Ok(consent) => consent,
        Err(newsletter::Error::InvalidName) => {
            let status = format!("Your subscription is not confirmed yet. {NAME}");
            return ask(ctx, &link, 422, Some(&status), &entry);
        }
        Err(error) => return Err(worker::Error::from(error.to_string())),
    };
    let confirm = sql::confirm(
        &config.newsletter,
        LIST,
        &link,
        &consent,
        &method(req),
        POLICY,
        now(),
    )
    .map_err(|e| worker::Error::from(e.to_string()))?;
    match newsletter_store::confirm(&ctx.db, &confirm).await {
        ConfirmDecision::Confirmed => notice(ctx, 200, "Subscribed", "You are on the list."),
        ConfirmDecision::AlreadyConfirmed => {
            notice(ctx, 200, "Subscribed", "You are already on the list.")
        }
        ConfirmDecision::LinkDoesNotWork => notice(ctx, 410, "Link not valid", GONE),
        ConfirmDecision::Unavailable => {
            worker::console_error!("newsletter confirm: storage failed");
            ask(ctx, &link, 503, Some(UNAVAILABLE), &entry)
        }
    }
}

/// The page of a refusal of `forms`; none of them wrote anything. A
/// refusal that keeps the entry shows the page again with the values and
/// a new stamp.
fn refused(ctx: &Ctx, link: &ConfirmLink, refusal: Refusal) -> Result<Response> {
    let code = refusal.status();
    match refusal {
        Refusal::TooFast(entry)
        | Refusal::TooOld(entry)
        | Refusal::Invalid(entry)
        | Refusal::Trap(entry)
        | Refusal::BadStamp(entry) => {
            if current(entry.value(VERSION_FIELD)) {
                ask(ctx, link, code, Some(AGAIN), &entry)
            } else {
                changed(ctx, link, entry.value("name").unwrap_or(""))
            }
        }
        Refusal::CrossSite | Refusal::TooLarge | Refusal::Malformed => {
            let again = path(link);
            let html = link_notice(
                &ctx.config.brand,
                "Not confirmed",
                CROSS_SITE,
                Some((&again, "Open the confirm page")),
            );
            link_page(code, html)
        }
    }
}
