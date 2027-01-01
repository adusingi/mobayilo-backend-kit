//! What an agent did, kept for its owner. The marked code is the example in
//! the README of `agent-activity`.

use crate::tools::{Own, REGISTRY};
use serde::{Deserialize, Serialize};
use worker_host::Error;
use worker_host::d1::{Param, Statement};

// README use: begin
use agent_activity::{Action, Effect, sql};
use agent_surface::Report;
use api_tokens::sql::ActiveToken;
use worker::D1Database;
use worker_host::d1;

/// What a tool does. The registry knows if it writes. Only the product knows
/// that other people can see the result. `None`: no tool of the registry.
fn effect_of(tool: &str) -> Option<Effect> {
    let tool = REGISTRY.tool(tool)?;
    Some(match tool.name {
        "publish_note" => Effect::Publish,
        _ if tool.effects.read_only => Effect::Read,
        _ => Effect::Change,
    })
}

/// The record of one call. `None`: this product does not keep it.
pub fn action<'a>(
    token: &'a ActiveToken,
    report: &'a Report,
    target: Option<&'a str>,
    now: i64,
) -> Option<Action<'a>> {
    let effect = effect_of(report.call).filter(|effect| *effect != Effect::Read)?;
    Some(Action {
        app: "notes",
        principal: token.principal(),
        at: now,
        token_id: token.id(),
        token_name: token.name(),
        tool: report.call,
        interface: report.interface.as_str(),
        outcome: report.outcome,
        effect,
        target,
    })
}

/// Keeps the record of one call. The action already happened, so a failure is
/// one log line and the reply goes out.
pub async fn keep(db: &D1Database, token: &ActiveToken, report: &Report, target: Option<&str>) {
    let Some(action) = action(token, report, target, worker_host::now()) else {
        return;
    };
    let kept = match sql::insert(&action) {
        Ok(insert) => d1::run(db, &insert).await.map_err(|e| e.to_string()),
        Err(error) => Err(error.to_string()),
    };
    if let Err(step) = kept {
        worker::console_error!("activity: {step}");
    }
}
// README use: end

/// A row of a list, as D1 gives it.
#[derive(Serialize, Deserialize)]
pub struct Row {
    id: i64,
    at: i64,
    token_id: i64,
    token_name: String,
    tool: String,
    interface: String,
    outcome: String,
    effect: String,
    target: Option<String>,
}

/// Saves the note `id` and its record together, or none of them.
pub async fn save_with_record(db: &D1Database, id: i64) -> Result<usize, Error> {
    let target = format!("note:{id}");
    let action = Action {
        app: "notes",
        principal: "ana",
        at: worker_host::now(),
        token_id: 900,
        token_name: "Batch",
        tool: "save_note",
        interface: "rest",
        outcome: "ok",
        effect: Effect::Change,
        target: Some(&target),
    };
    let change = Own(
        "INSERT INTO notes (id, principal, text) VALUES (?1, 'ana', 'batch')",
        vec![Param::Integer(id)],
    );
    let record = sql::insert(&action).map_err(|_| Error::Bind)?;
    // README batch: begin
    // `change` is a statement of the product, `record` is `sql::insert(&action)?`.
    let batch = d1::batch(db, &[&change as &dyn Statement, &record]).await?;
    // README batch: end
    batch.changes(1)
}
