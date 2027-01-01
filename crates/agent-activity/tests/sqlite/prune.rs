//! A prune removes old records only, of its own app or principal, and a
//! bounded number in one run.

use super::*;
use agent_activity::{Error, LATEST_UNIX_SECONDS};

#[tokio::test]
async fn a_prune_of_an_app_removes_its_oldest_records_in_steps() {
    let pool = database().await;
    mixed(&pool, 3).await;
    // Older than the third round: two rounds of three records in `notes`.
    let prune = sql::prune("notes", NOW + 2 * DAY, 4).unwrap();
    assert_eq!(run(&pool, &prune).await, 4);
    let left = stored(&pool).await;
    assert!([1, 5, 9, 10, 11, 12].iter().all(|id| left.contains(id)));
    // The oldest ones go first.
    assert!([2, 3, 4].iter().all(|id| !left.contains(id)), "{left:?}");
    assert_eq!(run(&pool, &prune).await, 2);
    assert_eq!(run(&pool, &prune).await, 0);
    // The time itself is not "older", and the other app keeps everything.
    assert_eq!(stored(&pool).await, [1, 5, 9, 10, 11, 12]);
}

#[tokio::test]
async fn a_prune_of_a_principal_removes_nothing_of_another() {
    let pool = database().await;
    mixed(&pool, 3).await;
    let old = sql::prune_principal("notes", "ana", NOW + DAY, 100).unwrap();
    assert_eq!(run(&pool, &old).await, 2);
    assert_eq!(run(&pool, &old).await, 0);
    assert_eq!(stored(&pool).await, [1, 2, 5, 6, 7, 8, 9, 10, 11, 12]);
    // An account that closes: every record, in steps.
    let all = sql::prune_principal("notes", "ana", LATEST_UNIX_SECONDS - 1, 3).unwrap();
    assert_eq!(run(&pool, &all).await, 3);
    // The oldest ones go first.
    assert_eq!(stored(&pool).await, [1, 2, 5, 6, 9, 10, 12]);
    assert_eq!(run(&pool, &all).await, 1);
    assert_eq!(stored(&pool).await, [1, 2, 5, 6, 9, 10]);
}

#[tokio::test]
async fn an_id_is_never_used_again() {
    let pool = database().await;
    mixed(&pool, 1).await;
    for app in ["notes", "other"] {
        let prune = sql::prune(app, NOW + 1, 100).unwrap();
        run(&pool, &prune).await;
    }
    assert!(stored(&pool).await.is_empty());
    add(&pool, ACTION).await;
    assert_eq!(stored(&pool).await, [5]);
}

#[test]
fn a_wrong_scope_time_or_number_of_rows_is_refused() {
    let prune = |app, before, limit| {
        let of_app = sql::prune(app, before, limit).map(drop);
        let of_principal = sql::prune_principal(app, "ana", before, limit).map(drop);
        assert_eq!(of_app, of_principal);
        of_app
    };
    assert_eq!(prune("notes", NOW, sql::MAX_ROWS), Ok(()));
    assert_eq!(prune("", NOW, 1), Err(Error::InvalidInput));
    for limit in [0, sql::MAX_ROWS + 1] {
        assert_eq!(prune("notes", NOW, limit), Err(Error::InvalidInput));
    }
    for before in [-1, NOW * 1_000] {
        assert_eq!(prune("notes", before, 1), Err(Error::InvalidTime));
    }
    let nobody = sql::prune_principal("notes", "", NOW, 1).map(drop);
    assert_eq!(nobody, Err(Error::InvalidInput));
}
