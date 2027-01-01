//! `/sign-in/link`: the confirm page (`GET`, never signs in) and its
//! `POST` (passwordless-auth README, steps 7 and 8, then step 9).

use super::Ctx;
use super::session::redeem;
use crate::config::{PURPOSE, encode_hex, random_bytes};
use crate::http::{body_fits, header, page, redirect, same_origin, with_cookies};
use crate::pages::{self, Confirm};
use crate::store::{PrincipalRow, Reserved};
use passwordless_auth::sql::{self, LinkConfirmation};
use passwordless_auth::{MAX_CONFIRM_FORM_BYTES, PENDING_COOKIE, Verdict, clear_cookie, evaluate};
use worker::{Request, Response, Result};
use worker_host::{d1, method, now};

/// `GET /sign-in/link?id=…&token=…`: stores a fresh one-time nonce and
/// shows the address. Every failure shows the same neutral page.
pub async fn get(ctx: &Ctx, req: &Request) -> Result<Response> {
    let config = &ctx.config;
    let brand = config.brand.as_str();
    let url = req.url()?;
    let gone = || page(200, pages::link_gone(brand), None);
    let Ok(confirm) = sql::open_confirm(
        &config.app,
        PURPOSE,
        &method(req),
        url.query().unwrap_or(""),
        now(),
    ) else {
        return gone();
    };
    // ONE statement. Never log the query string: it holds the link token.
    let Ok(Some(row)) = d1::one::<PrincipalRow>(&ctx.db, &confirm.statement()).await else {
        return gone();
    };
    let script_nonce = encode_hex(&random_bytes()?);
    let html = pages::confirm(
        brand,
        &Confirm {
            principal: &row.principal,
            identifier: confirm.identifier(),
            token: confirm.link_token(),
            nonce: confirm.nonce(),
            script_nonce: &script_nonce,
        },
    );
    let response = page(200, html, Some(&script_nonce))?;
    with_cookies(response, &[confirm.set_cookie(row.expires_at)])
}

/// `POST /sign-in/link`: the crate reads the raw body and `Cookie` header;
/// the link reserves only with the nonce of this browser's newest page.
pub async fn post(ctx: &Ctx, req: &mut Request) -> Result<Response> {
    let brand = ctx.config.brand.as_str();
    let refused = || page(400, pages::refused(brand), None);
    if !same_origin(req, &ctx.config.origin) || !body_fits(req, MAX_CONFIRM_FORM_BYTES) {
        return refused();
    }
    let cookie_header = header(req, "cookie");
    let body = req.text().await?;
    let Ok(confirmation) =
        LinkConfirmation::from_post(&method(req), cookie_header.as_deref(), &body)
    else {
        return refused();
    };
    let clear = confirmation.clear_cookie();
    match check(ctx, &confirmation).await {
        Some(session_cookie) => {
            let cookies = [session_cookie, clear, clear_cookie(PENDING_COOKIE)];
            with_cookies(redirect("/account")?, &cookies)
        }
        None => with_cookies(refused()?, &[clear]),
    }
}

/// Every refusal is `None`, as for the code.
async fn check(ctx: &Ctx, confirmation: &LinkConfirmation) -> Option<String> {
    let config = &ctx.config;
    let reserve = sql::reserve_link(&config.app, PURPOSE, confirmation, now()).ok()?;
    let row: Reserved = d1::one(&ctx.db, reserve.statement()).await.ok()??;
    let reservation = reserve.reserved(row.into()).ok()?;
    match evaluate(&config.keys, reservation, now()) {
        Verdict::Proven(proposal) => redeem(ctx, proposal).await,
        Verdict::Refused => None,
    }
}
