//! The query plan of the send limit (`RECORD_SEND`, the statement that
//! changed in 0.3.0) uses an index for every count, also with 1 000 000
//! rows of other networks and the statistics of `ANALYZE`.

use super::limits::Sent;
use super::network::from_network;
use super::*;
use passwordless_auth::sql::{self, SendSubject, Statement, Value};
use passwordless_auth::{ChallengePolicy, issue};
use sqlx::Row;

const NOW: i64 = 1_000_000;

/// The lines of `EXPLAIN QUERY PLAN` for `statement`.
async fn plan(pool: &SqlitePool, statement: &Statement<'_>) -> Vec<String> {
    let explain = format!("EXPLAIN QUERY PLAN {}", statement.sql());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(explain));
    for value in statement.params() {
        query = match *value {
            Value::Null => query.bind(None::<i64>),
            Value::Integer(number) => query.bind(number),
            Value::Text(text) => query.bind(text.to_owned()),
            Value::Blob(bytes) => query.bind(bytes.to_vec()),
        };
    }
    let rows = query.fetch_all(pool).await.unwrap();
    rows.iter()
        .map(|row| row.get::<String, _>("detail"))
        .collect()
}

#[tokio::test]
async fn every_count_of_the_send_limit_uses_an_index_with_a_million_other_rows() {
    let fixture = Fixture::new("plans").await;
    let pool = &fixture.first;
    // A bulk insert is faster without the indexes; SCHEMA makes them again.
    for index in [
        "address",
        "client",
        "principal",
        "codes",
        "challenge",
        "network",
    ] {
        let drop = format!("DROP INDEX passwordless_sends_{index}");
        sqlx::query(sqlx::AssertSqlSafe(drop))
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000000) \
         INSERT INTO passwordless_sends (app, address_digest, client_digest, principal_digest, \
         sent_at, challenge_id, with_code, network_digest) \
         SELECT 'app-a', randomblob(32), randomblob(32), randomblob(32), ?1 - (i % 86400), \
         'other-' || i, 0, randomblob(32) FROM n",
    )
    .bind(NOW)
    .execute(pool)
    .await
    .unwrap();
    sqlx::raw_sql(sql::SCHEMA).execute(pool).await.unwrap();
    sqlx::query("ANALYZE").execute(pool).await.unwrap();
    let key = keys();
    let new = issue(
        &key,
        ChallengePolicy::default(),
        "app-a",
        "a@example.com",
        "sign-in",
        NOW,
    );
    let new = new.unwrap();
    let digest = |kind: &str| key.limit_subject("app-a", kind, kind);
    let (address, client, network) = (digest("address"), digest("client"), digest("network"));
    let send = SendSubject {
        limits: SendLimits::default(),
        address_digest: &address,
        client_digest: &client,
        network_digest: &network,
    };
    let lines = plan(pool, &sql::issue(new.record(), &send, None)[0]).await;
    let searches = lines
        .iter()
        .filter(|line| line.starts_with("SEARCH passwordless_sends USING"));
    assert_eq!(searches.count(), 9, "one per count: {lines:?}");
    assert!(
        lines.iter().any(|line| line.contains(
            "INDEX passwordless_sends_network (app=? AND network_digest=? AND sent_at>?)"
        )),
        "{lines:?}"
    );
    for line in &lines {
        assert!(
            !line.starts_with("SCAN") || line == "SCAN CONSTANT ROW",
            "{lines:?}"
        );
    }
    let started = std::time::Instant::now();
    let sent = from_network(
        pool,
        SendLimits::default(),
        "a@example.com",
        ("c", "n"),
        NOW,
    )
    .await;
    assert_eq!(sent, Sent::Code);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}
