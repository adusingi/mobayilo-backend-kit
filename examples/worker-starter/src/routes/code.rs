//! `POST /sign-in/code`: the code, only from the browser that asked
//! (passwordless-auth README, step 6, then step 9).

use super::Ctx;
use super::session::redeem;
use crate::config::PURPOSE;
use crate::http::{cookie, form, page, redirect, same_origin, with_cookies};
use crate::pages;
use crate::store::Reserved;
use passwordless_auth::sql;
use passwordless_auth::{PENDING_COOKIE, Verdict, clear_cookie, evaluate, session_digest};
use worker::{Request, Response, Result};
use worker_host::{d1, now};

/// Reserves one attempt, compares the code, and redeems on a match.
pub async fn post(ctx: &Ctx, req: &mut Request) -> Result<Response> {
    let brand = ctx.config.brand.as_str();
    if !same_origin(req, &ctx.config.origin) {
        return page(
            403,
            pages::notice(brand, "Refused", "This form must come from this site."),
            None,
        );
    }
    let pending = cookie(req, PENDING_COOKIE);
    let code = form(req, ["code"]).await;
    let (Some(pending), Some([code])) = (pending, code) else {
        return page(400, pages::code(brand, pages::REFUSED), None);
    };
    match check(ctx, &pending, &code).await {
        Some(session_cookie) => {
            let cookies = [session_cookie, clear_cookie(PENDING_COOKIE)];
            with_cookies(redirect("/account")?, &cookies)
        }
        None => page(400, pages::code(brand, pages::REFUSED), None),
    }
}

/// Every refusal is `None`: no slot, wrong browser, wrong code, expiry,
/// lost claim and storage errors look the same.
async fn check(ctx: &Ctx, pending: &str, code: &str) -> Option<String> {
    let config = &ctx.config;
    let digest = session_digest(pending);
    let reserve = sql::reserve_code(&config.app, PURPOSE, &digest, code, now()).ok()?;
    // ONE statement: the guarded UPDATE counts the attempt first.
    let row: Reserved = d1::one(&ctx.db, reserve.statement()).await.ok()??;
    let reservation = reserve.reserved(row.into()).ok()?;
    // A clock read after the reservation returned.
    match evaluate(&config.keys, reservation, now()) {
        Verdict::Proven(proposal) => redeem(ctx, proposal).await,
        Verdict::Refused => None,
    }
}
