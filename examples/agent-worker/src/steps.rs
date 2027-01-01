//! The small examples of the READMEs of `worker-host` and `agent-activity`,
//! and the route of the test that runs them.

use worker::{Env, Response};

// README statements: begin
use api_tokens::sql::{self, CreateMode};
use api_tokens::{NewToken, Permissions};
use serde::Deserialize;
use worker::D1Database;
use worker_host::{d1, now};

#[derive(Deserialize)]
struct Id {
    id: i64,
}

/// Stores a token that may only read, as one transaction, and gives its id.
/// `None`: the owner has 10 active tokens already.
async fn store(db: &D1Database, owner: &str, token: &NewToken) -> worker::Result<Option<i64>> {
    let may = Permissions::new(["read"]).map_err(|e| e.to_string())?;
    let most = CreateMode::AtMost(10);
    let create = sql::create("notes", owner, token, "Laptop", &may, most, now());
    let create = create.map_err(|e| e.to_string())?;
    let batch = d1::batch(db, create.statements()).await?;
    let ids: Vec<i64> = batch.rows::<Id>(0)?.iter().map(|row| row.id).collect();
    Ok(create.stored_id(&[&ids]).map_err(|e| e.to_string())?)
}

/// `false`: this owner has no active token with this id.
async fn revoke(db: &D1Database, owner: &str, id: i64) -> worker::Result<bool> {
    let revoke = sql::revoke("notes", owner, id, now()).map_err(|e| e.to_string())?;
    Ok(d1::run(db, &revoke).await? == 1)
}
// README statements: end

// README mail: begin
use mail_delivery::{DeliveryOutcome, MailTransport, Message};
use worker_host::mail;

/// `Err`: the message could not be prepared, and nothing was sent.
pub async fn send(transport: &MailTransport, message: &Message) -> worker::Result<DeliveryOutcome> {
    let prepared = transport.prepare(message).map_err(|e| e.to_string())?;
    Ok(mail::send(&prepared).await)
}
// README mail: end

// README prune: begin
/// Removes at most 1,000 records that are older than 90 days.
async fn prune(db: &D1Database) -> worker::Result<usize> {
    let before = worker_host::now() - 90 * 86_400;
    let prune = agent_activity::sql::prune("notes", before, 1_000).map_err(|e| e.to_string())?;
    Ok(d1::run(db, &prune).await?)
}
// README prune: end

/// Runs them: a token is stored and revoked two times, then the prune.
pub async fn answer(env: &Env) -> worker::Result<Response> {
    let db = env.d1("DB")?;
    let format = api_tokens::TokenFormat::new("notes_").map_err(|e| e.to_string())?;
    let token = format.generate().map_err(|e| e.to_string())?;
    let id = store(&db, "steps", &token).await?.unwrap_or_default();
    let other = revoke(&db, "ana", id).await?;
    let first = revoke(&db, "steps", id).await?;
    let second = revoke(&db, "steps", id).await?;
    Response::from_json(&serde_json::json!({
        "revoked": [other, first, second],
        "removed": prune(&db).await?,
    }))
}
