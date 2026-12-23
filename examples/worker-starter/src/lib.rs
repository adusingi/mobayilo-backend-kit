//! A copy-ready Cloudflare Worker: sign-in by email with a 6-digit code
//! or a link, a session, one protected page, sign-out and sign-out
//! everywhere, a contact form with spam protection, and a newsletter list
//! (subscribe, confirm, unsubscribe). Storage is D1; mail is ZeptoMail, or
//! Mailpit in development.
//!
//! Modules: `config` reads and checks the settings, `routes` holds the
//! handlers, `store` is the D1 adapter for the statements of
//! `passwordless_auth::sql`, `contact_store` the one for `forms::sql`,
//! `newsletter_store` the one for `newsletter::sql`, `limits` the counter of
//! `rate-limit` over the rate-limit bindings, `mail` renders the email and sends it with
//! `fetch`, `http` reads requests and builds responses, `pages` and
//! `newsletter_pages` are the HTML.

mod config;
mod contact_store;
mod http;
mod limits;
mod mail;
mod newsletter_pages;
mod newsletter_store;
mod pages;
mod routes;
mod store;

use config::{Config, setting};
use routes::{Ctx, now};
use worker::{Context, Env, Request, Response, ScheduleContext, ScheduledEvent, event};

/// Every request. A bad setting or a storage error gives a neutral error
/// page; the log line names only the setting or the step, never a value.
#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> worker::Result<Response> {
    let brand = setting(&env, "APP_NAME").unwrap_or_else(|| "Sign in".to_owned());
    let error = |status: u16, text: &str| {
        http::page(
            status,
            pages::notice(&brand, "Something went wrong", text),
            None,
        )
    };
    let config = match Config::load(&env) {
        Ok(config) => config,
        Err(problem) => {
            worker::console_error!("configuration: {} is missing or invalid", problem.0);
            return error(503, "This site is not configured. Try again later.");
        }
    };
    let ctx = Ctx {
        config,
        db: env.d1("DB")?,
        env,
    };
    match routes::handle(&ctx, req).await {
        Ok(response) => Ok(response),
        Err(_) => {
            worker::console_error!("request failed (storage or runtime)");
            error(500, "Try again in a moment.")
        }
    }
}

/// Housekeeping from the cron trigger: one D1 batch deletes challenges,
/// sends and sessions that ended more than a day ago, the contact sends
/// older than 7 days (the longest stamp policy, so no replay comes back),
/// and the pending newsletter rows older than 30 days (the longest
/// validity of a confirmation link). Confirmed and unsubscribed rows stay.
#[event(scheduled)]
async fn scheduled(_event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    let Ok(db) = env.d1("DB") else {
        worker::console_error!("prune: no D1 binding");
        return;
    };
    let Ok(statements) = passwordless_auth::sql::prune(now()) else {
        return;
    };
    if store::batch(&db, &statements).await.is_err() {
        worker::console_error!("prune: batch failed");
    }
    let contact = forms::sql::prune(now())
        .map_err(|e| worker::Error::from(e.to_string()))
        .and_then(|statement| contact_store::prune(&db, &statement));
    let pruned = match contact {
        Ok(prepared) => prepared.run().await.map(|_| ()),
        Err(error) => Err(error),
    };
    if pruned.is_err() {
        worker::console_error!("prune: contact sends failed");
    }
    let newsletter = match newsletter::sql::prune(now()) {
        Ok(statement) => newsletter_store::run(&db, &statement).await,
        Err(error) => Err(worker::Error::from(error.to_string())),
    };
    if newsletter.is_err() {
        worker::console_error!("prune: newsletter failed");
    }
}
