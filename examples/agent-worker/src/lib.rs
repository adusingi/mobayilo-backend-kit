//! A test Worker for `worker-host`: notes that an agent can list, save
//! and publish, with a token that has the permission for it. `scripts/e2e.py`
//! runs it on the local Workers runtime. The marked code is the example in
//! the README of `worker-host`.
//!
//! Modules: `tools` is the registry and its D1 backend, `activity` keeps what
//! an agent did, `checks` has the routes that only the test uses, and `steps`
//! the small examples of the READMEs.

mod activity;
mod checks;
mod steps;
mod tools;

// README use: begin
use agent_surface::Admission;
use api_tokens::{TokenFormat, sql::TouchInterval};
use rate_limit::{Level, Levels, OnFailure, Period};
use worker::{Context, Env, Request, Response, event};
use worker_host::caller::{Rules, caller};
use worker_host::limits::Bindings;
use worker_host::surface::{self, Origin};

/// The same names, limits and periods as the bindings in `wrangler.jsonc`.
const LEVELS: Levels = Levels {
    outer: Level::new("RATE_LIMIT_OUTER", 30, Period::Sixty, OnFailure::Refuse),
    anonymous: Level::new("RATE_LIMIT_ANONYMOUS", 5, Period::Ten, OnFailure::Refuse),
    token: Level::new("RATE_LIMIT_TOKEN", 20, Period::Sixty, OnFailure::Refuse),
};

/// The permission that each token tool needs. No answer: no token runs it, so a
/// new tool that somebody forgets here is closed.
fn permission_of(tool: &str) -> Option<&'static str> {
    match tool {
        "save_note" => Some("write"),
        "publish_note" => Some("publish"),
        _ => None,
    }
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    if req.path().starts_with("/checks/") {
        return checks::answer(&mut req, &env).await;
    }
    let origin = Origin::new(&env.var("APP_ORIGIN")?.to_string())?;
    let format = TokenFormat::new("notes_").map_err(|e| e.to_string())?;
    let db = env.d1("DB")?;
    let rules = Rules {
        app: "notes",
        format: &format,
        levels: &LEVELS,
        touch: TouchInterval::default(),
    };
    // 1. The headers only: the limits and the token, before the body is read.
    let counter = Bindings::new(&env);
    let caller = match caller(&req, &counter, &db, &ctx, &rules).await {
        Ok(caller) => caller,
        Err(step) => {
            worker::console_error!("caller: {step}");
            return Response::error("Try again later.", 503);
        }
    };
    let limited = matches!(caller.admission, Admission::RateLimited { .. });
    if limited && counter.failed() {
        return Response::error("Try again later.", 503);
    }
    // 2. The body, up to 64 KiB, and none for a caller that is refused.
    let request = surface::request(&mut req, &origin, &caller.admission).await?;
    // 3. The permission of the token, then the tool. `None`: another page.
    let notes = tools::Notes::new(env.d1("DB")?, caller.token.as_ref());
    let answer = caller.answer(&tools::REGISTRY, &request, &notes, &[], permission_of);
    match answer.await {
        Some(answer) => {
            // 4. What the agent did, before the reply goes.
            // README keep: begin
            if let (Some(token), Some(report)) = (&caller.token, &answer.report) {
                activity::keep(&db, token, report, notes.target().as_deref()).await;
            }
            // README keep: end
            Ok(surface::response(answer.response)?)
        }
        None => Response::error("Not found", 404),
    }
}
// README use: end

#[cfg(test)]
mod tests;
