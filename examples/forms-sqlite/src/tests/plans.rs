//! Each count of the record statement, the stamp lookup and the prune use
//! an index, without statistics (D1 runs no `ANALYZE` by itself) and with
//! the statistics of `ANALYZE` on many rows.

use super::*;
use sqlx::Row;

/// The lines of `EXPLAIN QUERY PLAN` for `statement`.
async fn plan(pool: &SqlitePool, statement: &sql::Statement) -> Vec<String> {
    let explain = format!("EXPLAIN QUERY PLAN {}", statement.sql());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(explain));
    for value in statement.params() {
        query = match value {
            sql::Value::Integer(number) => query.bind(*number),
            sql::Value::Text(text) => query.bind(*text),
            sql::Value::Blob(bytes) => query.bind(bytes.to_vec()),
        };
    }
    let rows = query.fetch_all(pool).await.unwrap();
    rows.iter()
        .map(|row| row.get::<String, _>("detail"))
        .collect()
}

async fn check_plans(pool: &SqlitePool) {
    let sent = accepted(NOW);
    let record = sql::record(
        &KEYS,
        &sent,
        "client:1",
        "network:1",
        DailyLimits::DEFAULT,
        NOW,
    );
    let record = record.unwrap();
    let [insert, find] = record.statements() else {
        panic!("one batch of two statements");
    };
    assert_eq!(
        plan(pool, find).await,
        ["SEARCH form_sends USING COVERING INDEX sqlite_autoindex_form_sends_1 (stamp_digest=?)"]
    );
    let lines = plan(pool, insert).await;
    let mut searches: Vec<&str> = lines
        .iter()
        .filter(|line| line.contains("form_sends"))
        .map(String::as_str)
        .collect();
    searches.sort_unstable();
    assert_eq!(
        searches,
        [
            "SEARCH form_sends USING COVERING INDEX form_sends_client (client_digest=? AND sent_at>?)",
            "SEARCH form_sends USING COVERING INDEX form_sends_form (form=? AND sent_at>?)",
            "SEARCH form_sends USING COVERING INDEX form_sends_network (network_digest=? AND sent_at>?)",
            "SEARCH form_sends USING COVERING INDEX sqlite_autoindex_form_sends_1 (stamp_digest=?)",
        ],
        "{lines:?}"
    );
    // The prune: an index search on the time (without statistics the time
    // index; with them SQLite can choose a skip-scan of the form index).
    let prune = sql::prune(NOW).unwrap();
    let lines = plan(pool, &prune).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("SEARCH form_sends USING "),
        "{lines:?}"
    );
    assert!(lines[0].ends_with("sent_at<?)"), "{lines:?}");
}

#[tokio::test]
async fn every_count_uses_an_index_without_statistics() {
    let fixture = Fixture::new("plans").await;
    let stat: Option<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_master WHERE name = 'sqlite_stat1'")
            .fetch_optional(&fixture.first)
            .await
            .unwrap();
    assert_eq!(stat, None, "no statistics");
    check_plans(&fixture.first).await;
    let prune = sql::prune(NOW).unwrap();
    assert_eq!(
        plan(&fixture.first, &prune).await,
        ["SEARCH form_sends USING INDEX form_sends_time (sent_at<?)"]
    );
}

#[tokio::test]
async fn every_count_uses_an_index_with_many_rows_and_statistics() {
    let fixture = Fixture::new("plans-rows").await;
    let pool = &fixture.first;
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200000) \
         INSERT INTO form_sends (form, stamp_digest, client_digest, network_digest, sent_at) \
         SELECT 'form-' || (i % 20), randomblob(32), randomblob(32), randomblob(32), ?1 - (i % 172800) FROM n",
    )
    .bind(NOW)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE").execute(pool).await.unwrap();
    check_plans(pool).await;
}
