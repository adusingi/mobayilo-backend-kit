//! The routes. Each handler gets the checked settings, the D1 binding and
//! the request; it returns a page or a redirect.
//!
//! | Method | Path | Handler |
//! | --- | --- | --- |
//! | GET | `/` | the email form |
//! | POST | `/sign-in` | [`issue::post`]: issue a challenge, send the email |
//! | GET, POST | `/sign-in/code` | [`code`]: the code form and its check |
//! | GET, POST | `/sign-in/link` | [`link`]: the confirm page and its `POST` |
//! | GET | `/account` | [`session::account`]: the protected page |
//! | POST | `/sign-out`, `/sign-out/everywhere` | [`session`] |
//! | GET, POST | `/contact` | [`contact`]: the contact form and its send |
//! | GET, POST | `/newsletter` | [`newsletter`]: the subscribe form |
//! | GET, POST | `/newsletter/confirm` | [`newsletter_confirm`]: the confirm page and its button |
//! | GET, POST | `/newsletter/unsubscribe` | [`newsletter_unsubscribe`]: the unsubscribe page, its button and the one-click `POST` |

mod code;
mod contact;
mod contact_mail;
mod issue;
mod link;
mod newsletter;
mod newsletter_confirm;
mod newsletter_mail;
mod newsletter_unsubscribe;
mod session;

use crate::config::Config;
use crate::http::{method, page};
use crate::pages;
use worker::{Context, D1Database, Env, Request, Response, Result};

/// What every handler needs.
pub struct Ctx {
    /// The checked settings.
    pub config: Config,
    /// The D1 binding `DB`.
    pub db: D1Database,
    /// The bindings, for the rate-limit bindings.
    pub env: Env,
    /// The context of the request, for `wait_until`: work that runs after
    /// the answer (the confirmation email of the newsletter).
    pub worker: Context,
}

/// Unix seconds from the Worker clock. `Date.now()` is milliseconds; every
/// crate builder refuses milliseconds.
pub fn now() -> i64 {
    (worker::js_sys::Date::now() / 1000.0).floor() as i64
}

/// Routes one request.
pub async fn handle(ctx: &Ctx, mut req: Request) -> Result<Response> {
    let path = req.path();
    let brand = ctx.config.brand.as_str();
    match (method(&req).as_str(), path.as_str()) {
        ("GET", "/") => match session::signed_in(ctx, &req).await? {
            Some(_) => crate::http::redirect("/account"),
            None => page(200, pages::sign_in(brand), None),
        },
        ("POST", "/sign-in") => issue::post(ctx, &mut req).await,
        ("GET", "/sign-in/code") => page(200, pages::code(brand, pages::SENT), None),
        ("POST", "/sign-in/code") => code::post(ctx, &mut req).await,
        ("GET", "/sign-in/link") => link::get(ctx, &req).await,
        ("POST", "/sign-in/link") => link::post(ctx, &mut req).await,
        ("GET", "/account") => session::account(ctx, &req).await,
        ("POST", "/sign-out") => session::sign_out(ctx, &mut req, false).await,
        ("POST", "/sign-out/everywhere") => session::sign_out(ctx, &mut req, true).await,
        ("GET", "/contact") => contact::get(ctx),
        ("POST", "/contact") => contact::post(ctx, &mut req).await,
        ("GET", "/newsletter") => newsletter::get(ctx),
        ("POST", "/newsletter") => newsletter::post(ctx, &mut req).await,
        ("GET", "/newsletter/confirm") => newsletter_confirm::get(ctx, &req).await,
        ("POST", "/newsletter/confirm") => newsletter_confirm::post(ctx, &mut req).await,
        ("GET", "/newsletter/unsubscribe") => newsletter_unsubscribe::get(ctx, &req),
        ("POST", "/newsletter/unsubscribe") => newsletter_unsubscribe::post(ctx, &req).await,
        _ => page(
            404,
            pages::notice(brand, "Not found", "This page does not exist."),
            None,
        ),
    }
}
