//! Routes that only `scripts/e2e.py` uses: each one runs a part of
//! `worker-host` on the real runtime and gives what came back as JSON.

use crate::activity::{Row, save_with_record};
use crate::steps;
use crate::tools::Own;
use agent_activity::sql;
use agent_surface::{Admission, Response as Answer};
use mail_delivery::{MailTransport, MailpitConfig, Message};
use rate_limit::{ClientKey, Level, OnFailure, Period, check_client};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{D1Database, Env, Request, Response, Result};
use worker_host::Error;
use worker_host::d1::{self, MAX_INTEGER, Param};
use worker_host::limits::Bindings;
use worker_host::surface::{self, Origin};

/// Answers `/checks/<name>`.
pub async fn answer(req: &mut Request, env: &Env) -> Result<Response> {
    let path = req.path();
    match path.trim_start_matches("/checks/") {
        "values" => values(&env.d1("DB")?).await,
        "guards" => guards(&env.d1("DB")?).await,
        "batch" => batch(&env.d1("DB")?).await,
        "activity" => page(req, &env.d1("DB")?).await,
        "steps" => steps::answer(env).await,
        "limits" => failures(env).await,
        "activity-batch" => together(&env.d1("DB")?).await,
        "headers" => {
            let answer = Answer::empty(200)
                .header("set-cookie", "a=1")
                .header("set-cookie", "b=2");
            Ok(surface::response(answer)?)
        }
        "request" => {
            let origin = Origin::new("https://notes.example.com")?;
            let request = surface::request(req, &origin, &Admission::Anonymous).await?;
            Response::from_json(&json!({
                "method": request.method,
                "origin": request.origin,
                "path": request.path,
                "query": request.query,
                "content_length": request.header("content-length"),
                "test_header": request.header("x-test"),
                "body_len": request.body.len(),
            }))
        }
        name => match name.strip_prefix("mail/") {
            Some(to) => send(env, to).await,
            None => Response::error("Not found", 404),
        },
    }
}

#[derive(Serialize, Deserialize)]
struct Sample {
    kinds: String,
    number: Option<i64>,
    text: Option<String>,
    bytes: Option<Vec<u8>>,
}

/// Each kind of parameter, written and read again.
async fn values(db: &D1Database) -> Result<Response> {
    let write = "INSERT OR REPLACE INTO samples (id, number, text, bytes) VALUES (?1, ?2, ?3, ?4)";
    let full = Own(
        write,
        vec![
            Param::Integer(1),
            Param::Integer(MAX_INTEGER),
            Param::Text("né 🙂"),
            Param::Blob(&[0, 127, 255]),
        ],
    );
    let empty = Own(
        write,
        vec![Param::Integer(2), Param::Null, Param::Null, Param::Null],
    );
    d1::run(db, &full).await?;
    d1::run(db, &empty).await?;
    let read = Own(
        "SELECT typeof(number) || ' ' || typeof(text) || ' ' || typeof(bytes) AS kinds, \
         number, text, bytes FROM samples WHERE id <= ?1 ORDER BY id",
        vec![Param::Integer(2)],
    );
    Response::from_json(&d1::rows::<Sample>(db, &read).await?)
}

/// An error as its text, which is what a log line of a host has.
fn shown<T: Serialize>(result: std::result::Result<T, Error>) -> serde_json::Value {
    result.map_or_else(|step| json!(step.to_string()), |value| json!(value))
}

/// The refusals, and the number of changed rows.
async fn guards(db: &D1Database) -> Result<Response> {
    let add = "INSERT OR REPLACE INTO samples (id, number) VALUES (?1, ?2)";
    for id in [11, 12] {
        d1::run(db, &Own(add, vec![Param::Integer(id), Param::Integer(0)])).await?;
    }
    let too_large = Own(
        add,
        vec![Param::Integer(13), Param::Integer(MAX_INTEGER + 1)],
    );
    let update = |from| {
        Own(
            "UPDATE samples SET number = number + 1 WHERE id BETWEEN ?1 AND 12",
            vec![Param::Integer(from)],
        )
    };
    let secret = Own(
        "INSERT INTO samples (id, number) VALUES (?1, json(?2))",
        vec![Param::Integer(14), Param::Text("secret-value")],
    );
    let ids = |to| {
        Own(
            "SELECT id FROM samples WHERE id BETWEEN 11 AND ?1",
            vec![Param::Integer(to)],
        )
    };
    #[derive(Serialize, Deserialize)]
    struct Id {
        id: i64,
    }
    #[derive(Serialize, Deserialize)]
    struct Other {
        other: i64,
    }
    Response::from_json(&json!({
        "too_large": shown(d1::run(db, &too_large).await),
        "changed_2": shown(d1::run(db, &update(11)).await),
        "changed_0": shown(d1::run(db, &update(99)).await),
        "failed": shown(d1::run(db, &secret).await),
        "one_of_0": shown(d1::one::<Id>(db, &ids(10)).await),
        "one_of_1": shown(d1::one::<Id>(db, &ids(11)).await),
        "one_of_2": shown(d1::one::<Id>(db, &ids(12)).await),
        "other_columns": shown(d1::rows::<Other>(db, &ids(12)).await),
        "after": shown(d1::rows::<Id>(db, &ids(20)).await),
    }))
}

/// A batch runs whole or not at all.
async fn batch(db: &D1Database) -> Result<Response> {
    let add = |id| {
        Own(
            "INSERT INTO samples (id, number) VALUES (?1, 5) RETURNING id",
            vec![Param::Integer(id)],
        )
    };
    let count = |from| {
        Own(
            "SELECT id FROM samples WHERE id BETWEEN ?1 AND 29",
            vec![Param::Integer(from)],
        )
    };
    let clear = Own(
        "DELETE FROM samples WHERE id BETWEEN ?1 AND 29",
        vec![Param::Integer(21)],
    );
    d1::run(db, &clear).await?;
    let good = d1::batch(db, &[add(21), add(22), count(21)]).await?;
    // The second statement breaks the primary key, so the first one is undone.
    let bad = d1::batch(db, &[add(23), add(21)]).await;
    Response::from_json(&json!({
        "row_counts": shown(good.row_counts()),
        "changes": shown(good.changes(0)),
        "no_such_result": shown(good.changes(3)),
        "bad": shown(bad.map(|_| "stored")),
        "stored": d1::rows::<serde::de::IgnoredAny>(db, &count(21)).await?.len(),
    }))
}

/// One page of the records of `ana`, as the page of the owner reads it:
/// `?token=`, `?before=` and `?limit=`. `rows_read` is the count of D1.
async fn page(req: &Request, db: &D1Database) -> Result<Response> {
    #[derive(Deserialize)]
    struct Query {
        token: Option<i64>,
        before: Option<i64>,
        limit: u32,
    }
    let Query {
        token,
        before,
        limit,
    } = req.query()?;
    let principal = "ana";
    // README page: begin
    // `limit`: the rows of one page, for example 20. `token`: only this token.
    let page = match token {
        Some(token) => sql::list_for_token("notes", principal, token, before, limit),
        None => sql::list("notes", principal, before, limit),
    };
    let page = page.map_err(|e| e.to_string())?;
    // README page: end
    let result = d1::prepare(db, &page)?.all().await?;
    let read = result.meta()?.and_then(|meta| meta.rows_read);
    Response::from_json(&json!({ "rows": result.results::<Row>()?, "rows_read": read }))
}

/// A change and its record in one batch, two times with the same note: the
/// second change fails, so its record is not stored either.
async fn together(db: &D1Database) -> Result<Response> {
    let first = save_with_record(db, 900).await;
    let second = save_with_record(db, 900).await;
    Response::from_json(&json!([shown(first), shown(second)]))
}

/// `Bindings::failed` after a level without a binding: one that goes on then,
/// and one that refuses.
async fn failures(env: &Env) -> Result<Response> {
    let client = ClientKey::from_address(None);
    let mut failed = Vec::new();
    for on_failure in [OnFailure::Allow, OnFailure::Refuse] {
        let level = Level::new("NO_BINDING", 1, Period::Ten, on_failure);
        let counter = Bindings::new(env);
        let passed = check_client(&counter, &level, &client).await.is_ok();
        failed.push((passed, counter.failed()));
    }
    Response::from_json(&failed)
}

/// One email to `<to>@example.com` through the provider of the test.
async fn send(env: &Env, to: &str) -> Result<Response> {
    let url = env.var("MAIL_URL")?.to_string();
    let config = MailpitConfig::new(&url, "noreply@example.com", "checks");
    let to = format!("{to}@example.com");
    let message = Message::new("check", to, "Check", "Check", None);
    let (Ok(config), Ok(message)) = (config, message) else {
        return Response::error("The check is wrong", 500);
    };
    let outcome = steps::send(&MailTransport::from(config), &message).await?;
    Response::ok(format!("{outcome:?}"))
}
