//! `sql::MIGRATION_0_3` on a database of 0.2.0 with rows: it keeps every
//! row, gives the schema of a new database, and the old rows count for no
//! network but still for their client.

use super::limits::Sent;
use super::network::from_network;
use super::*;
use passwordless_auth::SendRefusal;
use passwordless_auth::sql::{MIGRATION_0_3, SCHEMA};
use sqlx::Row;

/// The schema of 0.2.0, as a database of that release has it.
const SCHEMA_0_2_0: &str = include_str!("fixtures/schema_0_2_0.sql");
const NOW: i64 = 1_000_000;

/// A new database file with `schema`, and its directory.
async fn database(name: &str, schema: &str) -> (SqlitePool, OwnedDirectory) {
    let directory =
        std::env::temp_dir().join(format!("shared-auth-{name}-{}", random_hex().unwrap()));
    std::fs::create_dir(&directory).unwrap();
    let directory = OwnedDirectory(directory);
    let pool = connect(&directory.0.join("auth.sqlite3")).await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(schema.to_owned()))
        .execute(&pool)
        .await
        .unwrap();
    (pool, directory)
}

/// Every column of every table and every index with its columns.
async fn shape(pool: &SqlitePool) -> Vec<String> {
    let rows = sqlx::query(
        "SELECT m.type, m.name, p.name AS part, p.type AS kind, p.\"notnull\" AS required, p.pk \
         FROM sqlite_schema AS m JOIN pragma_table_info(m.name) AS p WHERE m.type = 'table' \
         UNION ALL SELECT m.type, m.name, i.name, m.tbl_name, i.seqno, 0 \
         FROM sqlite_schema AS m JOIN pragma_index_info(m.name) AS i WHERE m.type = 'index' \
         ORDER BY 1, 2, 3",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    rows.iter()
        .map(|row| {
            let text = |index: usize| row.try_get::<String, _>(index).unwrap_or_default();
            let number = |index: usize| row.try_get::<i64, _>(index).unwrap_or(-1);
            format!(
                "{} {} {} {} {} {}",
                text(0),
                text(1),
                text(2),
                text(3),
                number(4),
                number(5)
            )
        })
        .collect()
}

/// 50 sends of 0.2.0 from the client `c-old` in the last hour.
async fn old_rows(pool: &SqlitePool) {
    let client = keys().limit_subject("app-a", "client", "c-old");
    for index in 0..50 {
        let address = keys().limit_subject("app-a", "address", &format!("o{index}@example.com"));
        sqlx::query(
            "INSERT INTO passwordless_sends (app, address_digest, client_digest, \
             principal_digest, sent_at, challenge_id, with_code) \
             VALUES ('app-a', ?1, ?2, ?1, ?3, ?4, 0)",
        )
        .bind(address.to_vec())
        .bind(client.to_vec())
        .bind(NOW - 60)
        .bind(format!("old-{index}"))
        .execute(pool)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn the_migration_keeps_the_rows_and_gives_the_new_schema() {
    let (old, _old_dir) = database("migrate-old", SCHEMA_0_2_0).await;
    old_rows(&old).await;
    sqlx::raw_sql(MIGRATION_0_3).execute(&old).await.unwrap();
    let kept: (i64, i64) =
        sqlx::query_as("SELECT count(*), count(network_digest) FROM passwordless_sends")
            .fetch_one(&old)
            .await
            .unwrap();
    assert_eq!(kept, (50, 0), "every row stays, without a network");
    let (new, _new_dir) = database("migrate-new", SCHEMA).await;
    let migrated = shape(&old).await;
    assert_eq!(migrated, shape(&new).await);
    for part in [
        "passwordless_sends network_digest BLOB",
        "passwordless_sends_network network_digest",
    ] {
        assert!(
            migrated.iter().any(|line| line.contains(part)),
            "{part}: {migrated:?}"
        );
    }
    // SCHEMA is now a no-op; a second migration fails (D1 runs it once).
    sqlx::raw_sql(SCHEMA).execute(&old).await.unwrap();
    assert!(sqlx::raw_sql(MIGRATION_0_3).execute(&old).await.is_err());
    // The CHECK of the new column holds on the migrated table.
    let short = sqlx::query("UPDATE passwordless_sends SET network_digest = x'00' WHERE rowid = 1")
        .execute(&old)
        .await;
    assert!(short.is_err(), "a network digest is 32 bytes");
}

#[tokio::test]
async fn old_rows_count_for_no_network_and_still_for_their_client() {
    let (pool, _dir) = database("migrate-count", SCHEMA_0_2_0).await;
    old_rows(&pool).await;
    sqlx::raw_sql(MIGRATION_0_3).execute(&pool).await.unwrap();
    let limits = SendLimits::default().with_network_per_day(1).unwrap();
    let reached = Sent::Refused(SendRefusal::LimitReached);
    let new_client = ("c-new", "net-1");
    assert_eq!(
        from_network(&pool, limits, "a@example.com", new_client, NOW).await,
        Sent::Code
    );
    assert_eq!(
        from_network(&pool, limits, "b@example.com", ("c-2", "net-1"), NOW).await,
        reached
    );
    // The 50 old rows of `c-old` still fill its daily client limit.
    let old_client = ("c-old", "net-2");
    assert_eq!(
        from_network(&pool, limits, "c@example.com", old_client, NOW).await,
        reached
    );
}

#[tokio::test]
async fn the_new_schema_on_an_old_database_without_the_migration_fails() {
    let (pool, _dir) = database("migrate-missing", SCHEMA_0_2_0).await;
    assert!(sqlx::raw_sql(SCHEMA).execute(&pool).await.is_err());
}
