//! The two links of the newsletter (newsletter README, steps 6, 7, 9 and
//! 10). Each `GET` shows a page with one button and changes nothing, as
//! mail scanners open links; only the `POST` of the same URL acts. Every
//! answer is a link page: `no-store`, `Referrer-Policy: no-referrer`,
//! `X-Robots-Tag: noindex`. No request limit here: a bad link costs one
//! HMAC and no D1 row, and a limit must never stop an unsubscribe.

use super::newsletter::{LIST, POLICY};
use super::{Ctx, now};
use crate::http::{link_page, method, same_origin_without_referrer};
use crate::newsletter_pages::{self, link_notice};
use crate::newsletter_store;
use newsletter::sql::{self, ConfirmDecision};
use newsletter::{ConfirmLink, UnsubscribeLink};
use worker::{Request, Response, Result};

/// The answer to a link that cannot be read (missing, cut or changed).
const BAD_LINK: &str = "This link does not work. Open the whole link from the email.";

/// The raw query string of the request URL, or an empty one.
fn query(req: &Request) -> Result<String> {
    Ok(req.url()?.query().unwrap_or("").to_owned())
}

fn notice(ctx: &Ctx, status: u16, title: &str, text: &str) -> Result<Response> {
    link_page(status, link_notice(&ctx.config.brand, title, text))
}

/// `GET /newsletter/confirm?t=…`: the confirm page. No D1 statement.
pub fn confirm_get(ctx: &Ctx, req: &Request) -> Result<Response> {
    if ConfirmLink::read(&query(req)?).is_err() {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    }
    link_page(200, newsletter_pages::confirm(&ctx.config.brand))
}

/// `POST /newsletter/confirm?t=…`: the button. Same origin only (with the
/// `Origin: null` of a `no-referrer` page); the batch of `sql::confirm`.
pub async fn confirm_post(ctx: &Ctx, req: &Request) -> Result<Response> {
    if !same_origin_without_referrer(req, &ctx.config.origin) {
        return notice(
            ctx,
            403,
            "Not confirmed",
            "Your subscription is not confirmed. Open the link from the email, \
             then press the button on that page.",
        );
    }
    let Ok(link) = ConfirmLink::read(&query(req)?) else {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    };
    let confirm = sql::confirm(
        &ctx.config.newsletter,
        LIST,
        &link,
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
        ConfirmDecision::LinkDoesNotWork => notice(
            ctx,
            410,
            "Link not valid",
            "This link does not work any more. Subscribe again to get a new one.",
        ),
        ConfirmDecision::Unavailable => {
            worker::console_error!("newsletter confirm: storage failed");
            notice(
                ctx,
                503,
                "Not confirmed",
                "We could not confirm your subscription. Try again in a few minutes.",
            )
        }
    }
}

/// `GET /newsletter/unsubscribe?t=…`: the unsubscribe page. No D1
/// statement; the signature is checked so that a bad link says so.
pub fn unsubscribe_get(ctx: &Ctx, req: &Request) -> Result<Response> {
    if UnsubscribeLink::read(&ctx.config.newsletter, LIST, &query(req)?).is_err() {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    }
    link_page(200, newsletter_pages::unsubscribe(&ctx.config.brand))
}

/// `POST /newsletter/unsubscribe?t=…`: the button of the page, or the
/// one-click `POST` of a mail client (RFC 8058). `200` with a page, never a
/// redirect. The body is not read: the signed link alone says who
/// unsubscribes.
///
/// The only `POST` of this Worker without a same-origin check: the
/// one-click `POST` of a mail client comes from another origin, without a
/// cookie, with `multipart/form-data` or urlencoded, so the check would
/// refuse it. It can only unsubscribe the one person whose signed link it
/// is (newsletter README, "Why the unsubscribe `POST` has no same-origin
/// check").
pub async fn unsubscribe_post(ctx: &Ctx, req: &Request) -> Result<Response> {
    let Ok(link) = UnsubscribeLink::read(&ctx.config.newsletter, LIST, &query(req)?) else {
        return notice(ctx, 400, "Link not valid", BAD_LINK);
    };
    let statement = sql::unsubscribe(&link, &method(req), now())
        .map_err(|e| worker::Error::from(e.to_string()))?;
    if newsletter_store::run(&ctx.db, &statement).await.is_err() {
        worker::console_error!("newsletter unsubscribe: storage failed");
        return notice(
            ctx,
            503,
            "Not unsubscribed",
            "We could not unsubscribe you. Try again in a few minutes.",
        );
    }
    notice(
        ctx,
        200,
        "Unsubscribed",
        "You are unsubscribed. You get no more newsletters at this address.",
    )
}
