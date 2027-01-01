//! The query plans of the replace statements use an index, also with
//! 1 000 000 rows of other principals and the statistics of `ANALYZE`.

use super::*;
use api_tokens::sql::{self, Statement};
use sqlx::Row;

/// The lines of `EXPLAIN QUERY PLAN` for `statement`.
async fn plan(pool: &SqlitePool, statement: &Statement<'_>) -> Vec<String> {
    let explain = format!("EXPLAIN QUERY PLAN {}", statement.sql());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(explain));
    for value in statement.params() {
        query = match *value {
            sql::Value::Integer(number) => query.bind(number),
            sql::Value::Text(text) => query.bind(text.to_owned()),
            sql::Value::Blob(bytes) => query.bind(bytes.to_vec()),
        };
    }
    let rows = query.fetch_all(pool).await.unwrap();
    rows.iter()
        .map(|row| row.get::<String, _>("detail"))
        .collect()
}

#[tokio::test]
async fn the_replace_uses_the_index_with_a_million_other_rows() {
    let fixture = Fixture::new("plans").await;
    let pool = &fixture.first;
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000000) \
         INSERT INTO api_tokens (app, principal, digest, hint, name, created_at, revoked_at) \
         SELECT 'app-a', 'other-' || (i % 50000), randomblob(32), 'app_live_AAAA', 'CI', ?1, \
         CASE WHEN i % 2 = 0 THEN ?1 END FROM n",
    )
    .bind(NOW)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE").execute(pool).await.unwrap();
    made(pool, APP, "user-1", CreateMode::AtMost(5)).await;
    let token = format().generate().unwrap();
    let mode = CreateMode::Replace {
        newest_seen: Some(1_000_001),
    };
    let batch = sql::create(APP, "user-1", &token, "CI", &NONE, mode, NOW).unwrap();
    for statement in batch.statements() {
        let lines = plan(pool, statement).await;
        assert!(lines.iter().any(|line| line.contains("USING")), "{lines:?}");
        for line in &lines {
            let scans = line.starts_with("SCAN") && line != "SCAN CONSTANT ROW";
            assert!(!scans, "{}: {lines:?}", statement.sql());
        }
    }
    let started = std::time::Instant::now();
    let results = crate::run_batch(pool, batch.statements()).await.unwrap();
    assert_eq!(results[0].len(), 1);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}
