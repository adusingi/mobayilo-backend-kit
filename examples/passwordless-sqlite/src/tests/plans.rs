//! The query plan of the send limit (`RECORD_SEND`) gives each of its nine
//! counts its own index, with 1 000 000 rows of other networks of which
//! about 24 000 carry a code (the app ration, full for a day), with and
//! without the statistics of `ANALYZE` (D1 runs no `ANALYZE` by itself).
//! Review 20, H1: without statistics the two code counts per address and per
//! principal used the app-wide code index and read all its rows.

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

/// The index of each count: subquery number (SQLite numbers the three of
/// the `with_code` value 1 to 3, then the six of the `WHERE` 4 to 9) and
/// the indexes that may serve it.
const EXPECTED: [(u32, &[&str]); 9] = [
    (1, &["passwordless_sends_address"]),
    (2, &["passwordless_sends_principal"]),
    (3, &["passwordless_sends_codes"]),
    (
        4,
        &["passwordless_sends_address", "passwordless_sends_client"],
    ),
    (
        5,
        &["passwordless_sends_address", "passwordless_sends_client"],
    ),
    (6, &["passwordless_sends_client"]),
    (7, &["passwordless_sends_client"]),
    (8, &["passwordless_sends_address"]),
    (9, &["passwordless_sends_network"]),
];

/// (subquery number, index name) for each `SCALAR SUBQUERY n` of the plan.
fn indexes(lines: &[String]) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(number) = line.strip_prefix("SCALAR SUBQUERY ") else {
            continue;
        };
        let search = lines.get(index + 1).map_or("", String::as_str);
        let name = search
            .split(" INDEX ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .unwrap_or(search);
        found.push((number.parse().unwrap(), name.to_owned()));
    }
    found.sort();
    found
}

fn assert_each_count_has_its_index(lines: &[String], when: &str) {
    let found = indexes(lines);
    assert_eq!(found.len(), 9, "{when}: {lines:?}");
    for ((number, allowed), (seen, name)) in EXPECTED.iter().zip(&found) {
        assert_eq!(number, seen, "{when}: {lines:?}");
        assert!(
            allowed.contains(&name.as_str()),
            "{when}, count {number}: {name}"
        );
    }
    for line in lines {
        let scans = line.starts_with("SCAN") && line != "SCAN CONSTANT ROW";
        assert!(!scans, "{when}: {lines:?}");
    }
}

#[tokio::test]
async fn every_count_of_the_send_limit_uses_its_own_index_with_a_million_other_rows() {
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
    // One row in 41 carries a code: about 24 400 in the day, 1 000 an hour.
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000000) \
         INSERT INTO passwordless_sends (app, address_digest, client_digest, principal_digest, \
         sent_at, challenge_id, with_code, network_digest) \
         SELECT 'app-a', randomblob(32), randomblob(32), randomblob(32), ?1 - (i % 86400), \
         'other-' || i, i % 41 = 0, randomblob(32) FROM n",
    )
    .bind(NOW)
    .execute(pool)
    .await
    .unwrap();
    sqlx::raw_sql(sql::SCHEMA).execute(pool).await.unwrap();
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
    let record_send = &sql::issue(new.record(), &send, None)[0];
    assert_each_count_has_its_index(&plan(pool, record_send).await, "no statistics");
    sqlx::query("ANALYZE").execute(pool).await.unwrap();
    assert_each_count_has_its_index(&plan(pool, record_send).await, "ANALYZE");
    let started = std::time::Instant::now();
    let sent = from_network(
        pool,
        SendLimits::default(),
        "a@example.com",
        ("c", "n"),
        NOW,
    )
    .await;
    assert!(!matches!(sent, Sent::Refused(_)), "{sent:?}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}
