//! The pages of a list, and who can read them.

use super::*;
use agent_activity::{Error, MAX_ID};

#[tokio::test]
async fn a_list_has_only_the_records_of_its_principal_newest_first() {
    let pool = database().await;
    mixed(&pool, 3).await;
    let list = sql::list("notes", "ana", None, 100).unwrap();
    assert_eq!(ids(&pool, &list).await, [12, 11, 8, 7, 4, 3]);
    let list = sql::list("other", "ana", None, 100).unwrap();
    assert_eq!(ids(&pool, &list).await, [9, 5, 1]);
    for (app, principal) in [("notes", "eve"), ("another", "ana"), ("notes", "ANA")] {
        let list = sql::list(app, principal, None, 100).unwrap();
        assert!(ids(&pool, &list).await.is_empty(), "{app} {principal}");
    }
    // A cursor of another principal gives no row of them.
    let list = sql::list("notes", "ben", Some(8), 100).unwrap();
    assert_eq!(ids(&pool, &list).await, [6, 2]);
}

#[tokio::test]
async fn a_list_of_one_token_needs_its_principal_too() {
    let pool = database().await;
    mixed(&pool, 3).await;
    let list = |principal, token| sql::list_for_token("notes", principal, token, None, 100);
    assert_eq!(ids(&pool, &list("ana", 7).unwrap()).await, [12, 8, 4]);
    assert_eq!(ids(&pool, &list("ana", 8).unwrap()).await, [11, 7, 3]);
    assert_eq!(ids(&pool, &list("ben", 7).unwrap()).await, [10, 6, 2]);
    assert!(ids(&pool, &list("ben", 8).unwrap()).await.is_empty());
    let other = sql::list_for_token("other", "ana", 7, None, 100).unwrap();
    assert_eq!(ids(&pool, &other).await, [9, 5, 1]);
}

#[tokio::test]
async fn new_records_do_not_move_the_pages() {
    let pool = database().await;
    mixed(&pool, 3).await;
    let (mut all, mut token) = (Vec::new(), Vec::new());
    let (mut before, mut before_token) = (None, None);
    // Four pages are enough; a list without its cursor would never end.
    for _ in 0..4 {
        let page = sql::list("notes", "ana", before, 2).unwrap();
        let page = ids(&pool, &page).await;
        let of_token = sql::list_for_token("notes", "ana", 7, before_token, 2).unwrap();
        let of_token = ids(&pool, &of_token).await;
        assert!(
            page.len() <= 2 && of_token.len() <= 2,
            "{page:?} {of_token:?}"
        );
        // The agent goes on while the owner reads, and its time can be equal.
        add(&pool, ACTION).await;
        before = page.last().copied().or(before);
        before_token = of_token.last().copied().or(before_token);
        all.extend(page);
        token.extend(of_token);
    }
    assert_eq!(all, [12, 11, 8, 7, 4, 3]);
    assert_eq!(token, [12, 8, 4]);
}

#[test]
fn a_wrong_scope_cursor_or_number_of_rows_is_refused() {
    let bad = Err(Error::InvalidInput);
    let list = |app, principal, before, limit| {
        let all = sql::list(app, principal, before, limit).map(drop);
        let token = sql::list_for_token(app, principal, 7, before, limit).map(drop);
        assert_eq!(all, token);
        all
    };
    assert_eq!(list("notes", "ana", Some(1), 1), Ok(()));
    assert_eq!(list("notes", "ana", Some(MAX_ID), sql::MAX_ROWS), Ok(()));
    assert_eq!(list("", "ana", None, 1), bad);
    assert_eq!(list("notes", "", None, 1), bad);
    for before in [0, -1, MAX_ID + 1] {
        assert_eq!(list("notes", "ana", Some(before), 1), bad);
    }
    for limit in [0, sql::MAX_ROWS + 1] {
        assert_eq!(list("notes", "ana", None, limit), bad);
    }
    assert_eq!(
        sql::list_for_token("notes", "ana", 0, None, 1).map(drop),
        bad
    );
}
