//! Review 20, M3 and L1: the reader of a create reads result 0 for both
//! modes, and after an unknown outcome the host finds its own new token by
//! its digest: "stored" or "not stored", never a guess.

use super::*;
use crate::run_batch;
use api_tokens::{Error, sql};
use sqlx::Row;

/// The `id` values of the rows of each result.
fn ids(results: &[Vec<sqlx::sqlite::SqliteRow>]) -> Vec<Vec<i64>> {
    let read = |row: &sqlx::sqlite::SqliteRow| row.try_get::<i64, _>("id").unwrap();
    results
        .iter()
        .map(|rows| rows.iter().map(read).collect())
        .collect()
}

fn slices(ids: &[Vec<i64>]) -> Vec<&[i64]> {
    ids.iter().map(Vec::as_slice).collect()
}

/// Runs the "find my new token" statement and reads it.
async fn find_new(pool: &SqlitePool, create: &sql::Create<'_>) -> Option<i64> {
    let rows = crate::store::rows(pool, &create.find_new()).await.unwrap();
    let ids: Vec<i64> = rows.iter().map(|row| row.try_get("id").unwrap()).collect();
    create.found_new_id(&ids).unwrap()
}

#[tokio::test]
async fn the_reader_reads_the_id_of_a_stored_replace_and_refuses_a_last_result_alone() {
    let fixture = Fixture::new("outcome-reader").await;
    made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let seen = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap()[0]
        .id;
    let token = format().generate().unwrap();
    let mode = CreateMode::Replace {
        newest_seen: Some(seen),
    };
    let create = sql::create(APP, "user-1", &token, "CI", &NONE, mode, NOW).unwrap();
    let results = run_batch(&fixture.first, create.statements())
        .await
        .unwrap();
    let ids = ids(&results);
    assert!(ids.last().unwrap().is_empty(), "the last result has no row");
    let stored = create.stored_id(&slices(&ids)).unwrap();
    assert_eq!(stored, Some(seen + 1));
    // Only the last result, as a host of 0.2.0 read it: an error, not "no row".
    assert_eq!(
        create.stored_id(&[ids[1].as_slice()]),
        Err(Error::InvalidInput)
    );
}

#[tokio::test]
async fn after_an_unknown_outcome_the_digest_tells_stored_from_not_stored() {
    let fixture = Fixture::new("outcome-unknown").await;
    made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let seen = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap()[0]
        .id;
    let mode = CreateMode::Replace {
        newest_seen: Some(seen),
    };
    let token = format().generate().unwrap();
    let create = sql::create(APP, "user-1", &token, "CI", &NONE, mode, NOW).unwrap();
    // A batch that never ran (the request failed before D1): not stored.
    assert_eq!(find_new(&fixture.first, &create).await, None);
    // The batch ran, and its reply was lost.
    run_batch(&fixture.first, create.statements())
        .await
        .unwrap();
    let found = find_new(&fixture.second, &create).await;
    assert!(found.is_some(), "stored: the host may show its token");
    // A retry of the same batch gives no row and no error: it is not "nothing changed".
    let again = run_batch(&fixture.second, create.statements())
        .await
        .unwrap();
    assert_eq!(create.stored_id(&slices(&ids(&again))).unwrap(), None);
    assert_eq!(find_new(&fixture.second, &create).await, found);
    assert!(active(&fixture.first, APP, token.reveal()).await.is_some());
    assert_eq!(
        active_count(&fixture.first, APP, "user-1").await,
        1,
        "the old key is revoked"
    );
}

#[tokio::test]
async fn a_new_token_of_another_principal_or_a_revoked_one_is_not_found() {
    let fixture = Fixture::new("outcome-scope").await;
    let token = format().generate().unwrap();
    let create = sql::create(
        APP,
        "user-1",
        &token,
        "CI",
        &NONE,
        CreateMode::AtMost(5),
        NOW,
    )
    .unwrap();
    let results = run_batch(&fixture.first, create.statements())
        .await
        .unwrap();
    let id = create.stored_id(&slices(&ids(&results))).unwrap().unwrap();
    let other = sql::create(
        APP,
        "user-2",
        &token,
        "CI",
        &NONE,
        CreateMode::AtMost(5),
        NOW,
    )
    .unwrap();
    assert_eq!(find_new(&fixture.first, &other).await, None);
    crate::revoke(&fixture.first, APP, "user-1", id, NOW)
        .await
        .unwrap();
    assert_eq!(
        find_new(&fixture.first, &create).await,
        None,
        "revoked: never show it"
    );
}
