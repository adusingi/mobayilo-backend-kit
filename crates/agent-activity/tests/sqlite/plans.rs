//! Each statement reads only the rows that it needs: the query plans, without
//! statistics (D1 runs no `ANALYZE` by itself) and with them on many rows.

use super::*;

/// The lines of `EXPLAIN QUERY PLAN` for `text`.
async fn explained(pool: &SqlitePool, text: &str, params: &Statement<'_>) -> Vec<String> {
    let query = bound(format!("EXPLAIN QUERY PLAN {text}"), params);
    let rows = query.fetch_all(pool).await.unwrap();
    rows.iter().map(|row| row.get("detail")).collect()
}

/// The summary for all principals of one app in a period, which a notice can
/// send each day. It is not a statement of the crate: it shows that the schema
/// can serve it. `INDEXED BY`: with statistics SQLite can choose another index
/// and read every row of the app.
const DAILY_SUMMARY: &str = "SELECT principal, token_id, token_name, tool, count(*) AS calls, \
min(at) AS first_at, max(at) AS last_at FROM agent_activity \
INDEXED BY agent_activity_time WHERE app = ?1 AND at >= ?2 AND at < ?2 + 86400 * ?3 AND effect = 'change' AND outcome = 'ok' \
GROUP BY principal, token_id, token_name, tool";

async fn check_plans(pool: &SqlitePool) {
    // The whole plan of a page is one search that ends at the cursor: no scan
    // and no sort, so the `LIMIT` stops it after the rows of the page.
    let list = sql::list("notes", "ana", Some(900), 20).unwrap();
    assert_eq!(
        explained(pool, list.sql(), &list).await,
        [
            "SEARCH agent_activity USING INDEX agent_activity_principal \
          (app=? AND principal=? AND rowid<?)"
        ]
    );
    let list = sql::list_for_token("notes", "ana", 7, Some(900), 20).unwrap();
    assert_eq!(
        explained(pool, list.sql(), &list).await,
        ["SEARCH agent_activity USING INDEX agent_activity_token \
          (app=? AND principal=? AND token_id=? AND rowid<?)"]
    );
    let by_id = "SEARCH agent_activity USING INTEGER PRIMARY KEY (rowid=?)";
    let prune = sql::prune("notes", NOW, 100).unwrap();
    assert_eq!(
        explained(pool, prune.sql(), &prune).await,
        [
            by_id,
            "LIST SUBQUERY 1",
            "SEARCH agent_activity USING COVERING INDEX agent_activity_time (app=? AND at<?)"
        ]
    );
    let prune = sql::prune_principal("notes", "ana", NOW, 100).unwrap();
    assert_eq!(
        explained(pool, prune.sql(), &prune).await,
        [
            by_id,
            "LIST SUBQUERY 1",
            "SEARCH agent_activity USING COVERING INDEX agent_activity_principal \
             (app=? AND principal=?)"
        ]
    );
    // The same three parameters: app, a time and a number.
    let period = sql::prune("notes", NOW, 1).unwrap();
    let summary = explained(pool, DAILY_SUMMARY, &period).await;
    let search = "SEARCH agent_activity USING INDEX agent_activity_time (app=? AND at>? AND at<?)";
    assert_eq!(summary[0], search, "{summary:?}");
}

#[tokio::test]
async fn every_statement_uses_its_index_without_statistics() {
    check_plans(&database().await).await;
}

#[tokio::test]
async fn every_statement_uses_its_index_with_many_rows_and_statistics() {
    // 200 principals with the same share, and then one that has almost all.
    for principal in [
        "'p' || (i % 200)",
        "CASE WHEN i % 1000 THEN 'ana' ELSE 'ben' END",
    ] {
        let pool = database().await;
        let fill = format!(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200000) \
             INSERT INTO agent_activity \
             (app, principal, at, token_id, token_name, tool, interface, outcome, effect) \
             SELECT 'notes', {principal}, {NOW} + i, i % 3 + 1, 'CI', 'save_note', 'mcp', 'ok', \
             'change' FROM n"
        );
        sqlx::query(AssertSqlSafe(fill))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("ANALYZE").execute(&pool).await.unwrap();
        check_plans(&pool).await;
    }
}
