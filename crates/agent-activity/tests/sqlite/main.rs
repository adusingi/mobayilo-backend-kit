//! Each statement on a real SQLite database, one unit at a time, as on D1.
#![allow(
    clippy::unwrap_used,
    missing_docs,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod insert;
mod list;
mod plans;
mod prune;

use agent_activity::sql::{self, Statement, Value};
use agent_activity::{Action, Effect};
use sqlx::sqlite::{SqliteArguments, SqlitePoolOptions, SqliteRow};
use sqlx::{AssertSqlSafe, Row, Sqlite, SqlitePool};

const NOW: i64 = 1_798_800_000;
const DAY: i64 = 86_400;

/// An empty database in memory with the schema, on one connection.
async fn database() -> SqlitePool {
    let options = SqlitePoolOptions::new().max_connections(1);
    let pool = options.connect("sqlite::memory:").await.unwrap();
    // A second run of the schema changes nothing.
    for _ in 0..2 {
        sqlx::raw_sql(sql::SCHEMA).execute(&pool).await.unwrap();
    }
    pool
}

/// `text` with the parameters of `statement`.
fn bound<'q>(
    text: String,
    statement: &Statement<'_>,
) -> sqlx::query::Query<'q, Sqlite, SqliteArguments> {
    let query = sqlx::query(AssertSqlSafe(text));
    let params = statement.params().iter();
    params.fold(query, |query, value| match value {
        Value::Null => query.bind(None::<String>),
        Value::Integer(number) => query.bind(*number),
        Value::Text(text) => query.bind(text.clone().into_owned()),
    })
}

async fn rows(pool: &SqlitePool, statement: &Statement<'_>) -> Vec<SqliteRow> {
    let query = bound(statement.sql().to_owned(), statement);
    query.fetch_all(pool).await.unwrap()
}

/// The ids that a list gives, in its order.
async fn ids(pool: &SqlitePool, statement: &Statement<'_>) -> Vec<i64> {
    let rows = rows(pool, statement).await;
    rows.iter().map(|row| row.get("id")).collect()
}

/// Runs a statement and gives the number of changed rows.
async fn run(pool: &SqlitePool, statement: &Statement<'_>) -> u64 {
    let query = bound(statement.sql().to_owned(), statement);
    query.execute(pool).await.unwrap().rows_affected()
}

/// A change of `ana` in the app `notes` with the token 7, at [`NOW`].
const ACTION: Action<'static> = Action {
    app: "notes",
    principal: "ana",
    at: NOW,
    token_id: 7,
    token_name: "Laptop",
    tool: "save_note",
    interface: "mcp",
    outcome: "ok",
    effect: Effect::Change,
    target: Some("note:12"),
};

async fn add(pool: &SqlitePool, action: Action<'_>) {
    assert_eq!(run(pool, &sql::insert(&action).unwrap()).await, 1);
}

/// One record for each of these, in turn: another app, another principal,
/// another token of `ana`, and the token 7 of `ana`. So the ids 4, 8, 12, ...
/// are the ones of token 7, and 3, 7, 11, ... of token 8.
async fn mixed(pool: &SqlitePool, rounds: i64) {
    for round in 0..rounds {
        let at = NOW + round * DAY;
        for (app, principal, token_id) in [
            ("other", "ana", 7),
            ("notes", "ben", 7),
            ("notes", "ana", 8),
            ("notes", "ana", 7),
        ] {
            let action = Action {
                app,
                principal,
                at,
                token_id,
                ..ACTION
            };
            add(pool, action).await;
        }
    }
}

/// Every id that is stored.
async fn stored(pool: &SqlitePool) -> Vec<i64> {
    let ids = sqlx::query_scalar("SELECT id FROM agent_activity ORDER BY id");
    ids.fetch_all(pool).await.unwrap()
}
