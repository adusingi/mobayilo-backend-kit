//! `GET /newsletter/unsubscribe?t=…` and its `POST` (newsletter README,
//! steps 9 and 10): the page with one button, and the `POST` of that
//! button or of the one-click button of a mail client (RFC 8058). The
//! `GET` checks the signature and changes nothing. No request limit here:
//! a bad link costs one HMAC and no D1 row, and a limit must never stop an
//! unsubscribe with a valid link.

use super::Ctx;
use super::newsletter::LIST;
use crate::http::link_page;
use crate::newsletter_pages::{self, link_notice};
use crate::newsletter_store;
use newsletter::UnsubscribeLink;
use newsletter::sql::{self, UnsubscribeDecision};
use worker::{Request, Response, Result};
use worker_host::{method, now};

const BAD_LINK: &str = "This link does not work. Open the whole link from the email.";
const DONE: &str = "You are unsubscribed. You get no more newsletters at this address.";
const OLDER: &str = "This link is from an older subscription. Use the link in your newest email.";
const UNAVAILABLE: &str = "We could not unsubscribe you. Try again in a few minutes.";

/// The signed link of the request, read from the raw query string.
fn link(ctx: &Ctx, req: &Request) -> Result<Option<UnsubscribeLink>> {
    let query = req.url()?.query().unwrap_or("").to_owned();
    Ok(UnsubscribeLink::read(&ctx.config.newsletter, LIST, &query).ok())
}

fn notice(ctx: &Ctx, status: u16, title: &str, text: &str) -> Result<Response> {
    link_page(status, link_notice(&ctx.config.brand, title, text, None))
}

/// `GET`: the page with the button. No D1 statement.
pub fn get(ctx: &Ctx, req: &Request) -> Result<Response> {
    if link(ctx, req)?.is_none() {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    }
    link_page(200, newsletter_pages::unsubscribe(&ctx.config.brand))
}

/// `POST`: one D1 batch, then its decision. `200` with a page for every
/// decision but `Unavailable` (`503`, so a mail client tries again), never
/// a redirect. The body is not read: the signed link alone says who
/// unsubscribes.
///
/// The only `POST` of this Worker without a same-origin check, on
/// purpose: the one-click `POST` of a mail client comes from another
/// origin, without a cookie, as `multipart/form-data` or urlencoded, so
/// the check would refuse it. It can only unsubscribe the one person whose
/// signed link it is (newsletter README, "Why the unsubscribe `POST` has
/// no same-origin check").
pub async fn post(ctx: &Ctx, req: &Request) -> Result<Response> {
    let Some(link) = link(ctx, req)? else {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    };
    let unsubscribe = sql::unsubscribe(&link, &method(req), now())
        .map_err(|e| worker::Error::from(e.to_string()))?;
    match newsletter_store::unsubscribe(&ctx.db, &unsubscribe).await {
        UnsubscribeDecision::Unsubscribed | UnsubscribeDecision::AlreadyUnsubscribed => {
            notice(ctx, 200, "Unsubscribed", DONE)
        }
        UnsubscribeDecision::NoSuchSubscription => notice(ctx, 200, "Older link", OLDER),
        UnsubscribeDecision::Unavailable => {
            worker::console_error!("newsletter unsubscribe: storage failed");
            notice(ctx, 503, "Not unsubscribed", UNAVAILABLE)
        }
    }
}
