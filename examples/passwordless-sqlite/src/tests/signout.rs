//! A4 (review 08): sign-out retires the session; the obvious `DELETE`
//! fails on the foreign key, and the contract does not need it.

use super::*;
use crate::store::bound;
use crate::{RedeemOutcome, SessionBearer, redeem_and_rotate};
use passwordless_auth::session_digest;
use passwordless_auth::sql;

async fn signed_in(fixture: &Fixture, principal: &str) -> SessionBearer {
    let issued = ask(&fixture.first, principal, ChallengePolicy::default()).await;
    let request = code(&issued, issued.secrets.code().unwrap());
    match redeem_and_rotate(&fixture.first, &keys(), request).await {
        RedeemOutcome::Authenticated(bearer) => bearer,
        RedeemOutcome::Refused => panic!("the right code signs in"),
    }
}

async fn is_live(pool: &SqlitePool, bearer: &SessionBearer) -> bool {
    let digest = session_digest(bearer.token());
    let statement = sql::select_signed_in_session("app-a", &digest, now_unix_seconds());
    bound(&statement)
        .fetch_optional(pool)
        .await
        .unwrap()
        .is_some()
}

#[tokio::test]
async fn a4_sign_out_retires_the_session_and_it_is_found_no_more() {
    let fixture = Fixture::new("a4").await;
    let bearer = signed_in(&fixture, "principal-a").await;
    let other = signed_in(&fixture, "principal-a").await;
    let digest = session_digest(bearer.token());
    // The obvious sign-out fails on the foreign key: that is why the
    // contract retires instead.
    let deleted = sqlx::query("DELETE FROM browser_sessions WHERE token_digest = ?")
        .bind(digest.to_vec())
        .execute(&fixture.first)
        .await;
    assert!(deleted.is_err());
    let retired = bound(&sql::retire_session("app-a", &digest))
        .execute(&fixture.first)
        .await
        .unwrap();
    assert_eq!(retired.rows_affected(), 1);
    assert!(!is_live(&fixture.first, &bearer).await);
    assert!(is_live(&fixture.first, &other).await, "only this session");
    // A second sign-out changes nothing.
    let again = bound(&sql::retire_session("app-a", &digest))
        .execute(&fixture.first)
        .await
        .unwrap();
    assert_eq!(again.rows_affected(), 0);
}

#[tokio::test]
async fn a4_sign_out_everywhere_retires_every_session_of_the_principal_only() {
    let fixture = Fixture::new("a4-everywhere").await;
    let first = signed_in(&fixture, "principal-a").await;
    let second = signed_in(&fixture, "principal-a").await;
    let stranger = signed_in(&fixture, "principal-b").await;
    let retired = bound(&sql::retire_principal_sessions("app-a", "principal-a"))
        .execute(&fixture.first)
        .await
        .unwrap();
    assert_eq!(retired.rows_affected(), 2);
    assert!(!is_live(&fixture.first, &first).await);
    assert!(!is_live(&fixture.first, &second).await);
    assert!(is_live(&fixture.first, &stranger).await);
    // Housekeeping later deletes the retired rows and their causes, in the
    // order of the foreign key (a retired session is kept for one day).
    crate::run_batch(
        &fixture.first,
        &sql::prune(now_unix_seconds() + 2 * 86_400).unwrap(),
    )
    .await
    .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM browser_sessions")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    assert_eq!(left, 0, "all sessions expired by then");
}
