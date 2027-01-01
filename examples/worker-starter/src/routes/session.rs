//! The signed-in session: redeem a proven proof, check the session, the
//! protected page and sign-out (passwordless-auth README, steps 9 to 11).

use super::Ctx;
use crate::config::{decode_hex, encode_hex, random_bytes};
use crate::http::{SESSION_COOKIE, cookie, form, page, redirect, same_origin, with_cookies};
use crate::pages;
use crate::store::{NewSession, PrincipalRow, SignedIn};
use passwordless_auth::sql::{self, SessionRotation};
use passwordless_auth::{
    ConsumeProposal, SessionLifetime, clear_cookie, csrf_matches, session_digest, set_cookie,
};
use std::time::Duration;
use worker::{Request, Response, Result};
use worker_host::{d1, now};

/// How long a signed-in session lives.
const SESSION_DAYS: u64 = 30;

/// Runs the redeem batch for a proven proof, at once, as ONE batch. On
/// success: the `Set-Cookie` value of the new session. Any failure (a lost
/// claim, a batch error) is `None`: the caller shows the neutral refusal.
pub async fn redeem(ctx: &Ctx, proposal: ConsumeProposal) -> Option<String> {
    let token = encode_hex(&random_bytes().ok()?);
    let csrf = random_bytes().ok()?;
    let digest = session_digest(&token);
    let rotation = SessionRotation {
        new_token_digest: &digest,
        new_csrf_state: &csrf,
        lifetime: SessionLifetime::new(Duration::from_secs(SESSION_DAYS * 86_400)).ok()?,
    };
    let redeem = sql::redeem(proposal, &rotation);
    let batch = d1::batch(&ctx.db, &redeem.statements()).await.ok()?;
    // Success only if the claim (result 0) returned one row.
    let claimed = batch.rows::<PrincipalRow>(0).ok()?;
    let session = batch.rows::<NewSession>(1).ok()?;
    let ([_], [session]) = (claimed.as_slice(), session.as_slice()) else {
        return None;
    };
    let max_age = session.expires_at - now();
    Some(set_cookie(SESSION_COOKIE, &token, max_age))
}

/// The signed-in session of the request, if any.
pub async fn signed_in(ctx: &Ctx, req: &Request) -> Result<Option<SignedIn>> {
    let Some(token) = cookie(req, SESSION_COOKIE) else {
        return Ok(None);
    };
    let digest = session_digest(&token);
    let session = d1::one(
        &ctx.db,
        &sql::select_signed_in_session(&ctx.config.app, &digest, now()),
    )
    .await?;
    Ok(session)
}

/// `GET /account`: the protected page.
pub async fn account(ctx: &Ctx, req: &Request) -> Result<Response> {
    match signed_in(ctx, req).await? {
        Some(session) => {
            let html = pages::account(
                &ctx.config.brand,
                &session.principal,
                &encode_hex(&session.csrf_state),
            );
            page(200, html, None)
        }
        None => redirect("/"),
    }
}

/// `POST /sign-out` and `POST /sign-out/everywhere`: same-origin and CSRF
/// checks, then retire the session (or every session of the principal and
/// its open challenges, in one batch). Sessions are never deleted.
pub async fn sign_out(ctx: &Ctx, req: &mut Request, everywhere: bool) -> Result<Response> {
    let config = &ctx.config;
    let brand = config.brand.as_str();
    let refused = || {
        page(
            403,
            pages::notice(brand, "Refused", "This request is not valid."),
            None,
        )
    };
    if !same_origin(req, &config.origin) {
        return refused();
    }
    let (Some(token), Some(session)) = (cookie(req, SESSION_COOKIE), signed_in(ctx, req).await?)
    else {
        return redirect("/");
    };
    let posted = form(req, ["csrf"])
        .await
        .and_then(|[csrf]| decode_hex::<32>(&csrf));
    if !posted.is_some_and(|posted| csrf_matches(&session.csrf_state, &posted)) {
        return refused();
    }
    if everywhere {
        d1::batch(
            &ctx.db,
            &sql::retire_principal_sessions(&config.app, &session.principal),
        )
        .await?;
    } else {
        let digest = session_digest(&token);
        d1::run(&ctx.db, &sql::retire_session(&config.app, &digest)).await?;
    }
    let text = if everywhere {
        "You are signed out on every device, and every open sign-in link and code stopped working."
    } else {
        "You are signed out."
    };
    let response = page(200, pages::notice(brand, "Signed out", text), None)?;
    with_cookies(response, &[clear_cookie(SESSION_COOKIE)])
}
