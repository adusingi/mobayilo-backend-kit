//! Each statement uses an index, without statistics (D1 runs no `ANALYZE`
//! by itself) and with the statistics of `ANALYZE` on many rows.

use super::*;
use sqlx::Row;

/// The lines of `EXPLAIN QUERY PLAN` for `statement`.
async fn plan(pool: &SqlitePool, statement: &sql::Statement<'_>) -> Vec<String> {
    let explain = format!("EXPLAIN QUERY PLAN {}", statement.sql());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(explain));
    for value in statement.params() {
        query = match *value {
            sql::Value::Null => query.bind(None::<&str>),
            sql::Value::Integer(number) => query.bind(number),
            sql::Value::Text(text) => query.bind(text),
            sql::Value::Blob(bytes) => query.bind(bytes.to_vec()),
        };
    }
    let rows = query.fetch_all(pool).await.unwrap();
    rows.iter()
        .map(|row| row.get::<String, _>("detail"))
        .collect()
}

const TABLE: &str = "newsletter_subscribers";

async fn check_plans(pool: &SqlitePool) {
    let request = Subscription::new(LIST, "ana@example.com", None, "footer").unwrap();
    let subscribe = sql::subscribe(&KEYS, &request, NOW).unwrap();
    // The insert reads no table; the conflict is found by the unique index.
    let lines = plan(pool, &subscribe.statement()).await;
    assert!(lines.iter().all(|line| !line.contains("SCAN")), "{lines:?}");
    let link = ConfirmLink::read(&format!("t={}", "ab".repeat(32))).unwrap();
    let consent = Consent::new(None, "v1").unwrap();
    let policy = ConfirmPolicy::DEFAULT;
    let batch = sql::confirm(&KEYS, LIST, &link, &consent, "POST", policy, NOW).unwrap();
    let [update, find] = batch.statements();
    let token = format!("SEARCH {TABLE} USING INDEX sqlite_autoindex_{TABLE}_1 (token_digest=?)");
    assert_eq!(plan(pool, &update).await, [token.as_str()]);
    assert_eq!(plan(pool, &find).await, [token.as_str()]);
    let page = sql::confirm_page(&KEYS, LIST, &link, policy, NOW).unwrap();
    assert_eq!(plan(pool, &page.statement()).await, [token.as_str()]);
    let query = unsubscribe_query(1);
    let link = UnsubscribeLink::read(&KEYS, LIST, &query).unwrap();
    let unsubscribe = sql::unsubscribe(&link, "POST", NOW).unwrap();
    let by_id = [format!(
        "SEARCH {TABLE} USING INTEGER PRIMARY KEY (rowid=?)"
    )];
    for statement in unsubscribe.statements() {
        assert_eq!(plan(pool, &statement).await, by_id);
    }
    let page = sql::confirmed_page(LIST, 0, 100).unwrap();
    assert_eq!(
        plan(pool, &page).await,
        [format!(
            "SEARCH {TABLE} USING INDEX {TABLE}_state (list=? AND state=? AND rowid>?)"
        )]
    );
    let count = sql::count_by_state(LIST).unwrap();
    assert_eq!(
        plan(pool, &count).await,
        [format!(
            "SEARCH {TABLE} USING COVERING INDEX {TABLE}_state (list=?)"
        )]
    );
    let forget = sql::forget("ana@example.com").unwrap();
    assert_eq!(
        plan(pool, &forget.statement()).await,
        [format!(
            "SEARCH {TABLE} USING INDEX {TABLE}_mailbox (mailbox=?)"
        )]
    );
    assert_eq!(
        plan(pool, &sql::prune(NOW).unwrap()).await,
        [format!(
            "SEARCH {TABLE} USING INDEX {TABLE}_pending (token_at<?)"
        )]
    );
}

#[tokio::test]
async fn every_statement_uses_an_index_without_statistics() {
    let fixture = Fixture::new("plans").await;
    let stat: Option<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_master WHERE name = 'sqlite_stat1'")
            .fetch_optional(&fixture.first)
            .await
            .unwrap();
    assert_eq!(stat, None, "no statistics");
    check_plans(&fixture.first).await;
}

#[tokio::test]
async fn every_statement_uses_an_index_with_many_rows_and_statistics() {
    let fixture = Fixture::new("plans-rows").await;
    let pool = &fixture.first;
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 100000) \
         INSERT INTO newsletter_subscribers (list, address, mailbox, state, consent, source, \
         token_digest, token_at, sent_at_1, created_at, confirmed_at, unsubscribed_at) \
         SELECT 'list-' || (i % 3), 'p' || i || '@example.com', 'p' || i || '@example.com', \
         CASE i % 10 WHEN 0 THEN 'pending' WHEN 1 THEN 'unsubscribed' ELSE 'confirmed' END, \
         'v1', 'test', CASE i % 10 WHEN 1 THEN NULL ELSE randomblob(32) END, \
         ?1 - (i % 5000000), ?1 - (i % 5000000), ?1 - (i % 5000000), \
         CASE i % 10 WHEN 0 THEN NULL WHEN 1 THEN NULL ELSE ?1 END, \
         CASE i % 10 WHEN 1 THEN ?1 END FROM n",
    )
    .bind(NOW)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE").execute(pool).await.unwrap();
    check_plans(pool).await;
}
