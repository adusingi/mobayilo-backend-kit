//! Who sends a request: the rate limits, then the token, as the decision
//! that `agent-surface` needs.

use crate::{Error, d1};
use agent_surface::Admission;
use api_tokens::sql::{self, ActiveToken, FoundRow, TouchInterval};
use api_tokens::{PresentedToken, TokenFormat};
use rate_limit::{Admitted, ClientKey, Counter, Denied, Levels, TokenKey, admit};
use serde::Deserialize;
use worker::{Context, D1Database};

/// The challenge for a token that is malformed, unknown or revoked.
const INVALID_TOKEN: &str = "Bearer error=\"invalid_token\"";

/// What the product decides about its callers.
pub struct Rules<'a> {
    /// The app of the token rows.
    pub app: &'a str,
    /// The shape of the tokens of this app.
    pub format: &'a TokenFormat,
    /// The limits; each one is counted by the binding of its name.
    pub levels: &'a Levels,
    /// How often "last used" is written at most.
    pub touch: TouchInterval,
}

/// The sender of one request.
pub struct Caller {
    /// The decision for `Registry::handle`.
    pub admission: Admission,
    /// The token, when it is active and within its limit. `Allowed` means
    /// only this: the host still checks what the token may do
    /// (`ActiveToken::allows`) and gives `Admission::Forbidden`.
    pub token: Option<ActiveToken>,
}

/// Decides who sends `req`. It reads the headers only, so call it before the
/// body is read.
///
/// The order is the one of `rate_limit::admit`: the client at the outer
/// level, then the token in D1, then the level of the token or of a caller
/// without one. The client is [`crate::client_address`]; without an address
/// all requests share one limit. "Last used" is written in `wait_until`, so
/// the reply does not wait for it, and its failure is one log line.
///
/// `Err`: the token could not be looked up. Answer 503; never go on as an
/// anonymous caller.
pub async fn caller(
    req: &worker::Request,
    counter: &impl Counter,
    db: &D1Database,
    ctx: &Context,
    rules: &Rules<'_>,
) -> Result<Caller, Error> {
    let header = |name| req.headers().get(name).ok().flatten();
    let credentials = Credentials {
        address: crate::client_address(req),
        authorization: header("authorization"),
        x_api_key: header("x-api-key"),
    };
    let caller = decide(counter, rules, &credentials, async |presented| {
        find(db, rules.app, &presented).await
    })
    .await?;
    if let Some(token) = &caller.token {
        used(db, ctx, rules, token);
    }
    Ok(caller)
}

/// The raw values of the headers that say who the caller is.
#[derive(Default)]
struct Credentials {
    address: Option<String>,
    authorization: Option<String>,
    x_api_key: Option<String>,
}

/// The decision, with the lookup of the token outside, so that tests run it
/// without a Worker.
async fn decide(
    counter: &impl Counter,
    rules: &Rules<'_>,
    from: &Credentials,
    lookup: impl AsyncFnOnce(PresentedToken) -> Result<Option<ActiveToken>, Error>,
) -> Result<Caller, Error> {
    let client = ClientKey::from_address(from.address.as_deref());
    let presented = rules
        .format
        .from_headers(from.authorization.as_deref(), from.x_api_key.as_deref());
    let admitted = admit(counter, rules.levels, &client, presented, async |token| {
        let active = lookup(token).await?;
        Ok(active.map(|active| (TokenKey::new(&active.id().to_string()), active)))
    })
    .await;
    let (admission, token) = match admitted {
        Ok(Admitted::Anonymous) => (Admission::Anonymous, None),
        Ok(Admitted::Token(active)) => (Admission::Allowed, Some(active)),
        Err(Denied::Limited(refusal)) => {
            let retry_after_secs = refusal.retry_after_secs();
            (Admission::RateLimited { retry_after_secs }, None)
        }
        Err(Denied::UnknownToken) => {
            let challenge = INVALID_TOKEN.to_owned();
            (Admission::Unauthorized { challenge }, None)
        }
        Err(Denied::Lookup(error)) => return Err(error),
    };
    Ok(Caller { admission, token })
}

/// The row of `FIND_ACTIVE_TOKEN` as D1 gives it.
#[derive(Deserialize)]
struct Row {
    id: i64,
    principal: String,
    name: String,
    digest: Vec<u8>,
    last_used_at: Option<i64>,
    permissions: String,
}

/// The active token of `app` that was presented, if there is one.
async fn find(
    db: &D1Database,
    app: &str,
    presented: &PresentedToken,
) -> Result<Option<ActiveToken>, Error> {
    let find = sql::find_active(app, presented).map_err(|_| Error::Token)?;
    let Some(row) = d1::one::<Row>(db, &find.statement()).await? else {
        return Ok(None);
    };
    let row = FoundRow {
        id: row.id,
        principal: row.principal,
        name: row.name,
        digest: row.digest,
        last_used_at: row.last_used_at,
        permissions: row.permissions,
    };
    find.accepted(row).map(Some).map_err(|_| Error::Token)
}

/// Writes "last used" when the last write is old enough.
fn used(db: &D1Database, ctx: &Context, rules: &Rules<'_>, token: &ActiveToken) {
    let prepared = match sql::touch(rules.app, token, rules.touch, crate::now()) {
        Ok(Some(statement)) => d1::prepare(db, &statement),
        Ok(None) => return,
        Err(_) => Err(Error::Token),
    };
    ctx.wait_until(async move {
        let written = match prepared {
            Ok(statement) => statement.run().await.is_ok(),
            Err(_) => false,
        };
        if !written {
            worker::console_error!("token: last used was not written");
        }
    });
}

#[cfg(test)]
#[path = "tests/caller.rs"]
mod tests;
