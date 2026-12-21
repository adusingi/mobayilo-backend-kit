//! A4 (review 08): sign-out retires the session; the obvious `DELETE`
//! fails on the foreign key, and the contract does not need it. L1
//! (review 10): "sign out everywhere" also ends the open challenges.

use super::*;
use crate::redeem::reserved_row;
use crate::store::bound;
use crate::{RedeemOutcome, SessionBearer, redeem_and_rotate, run_batch};
use passwordless_auth::sql::{self, SessionRotation};
use passwordless_auth::{Verdict, evaluate, session_digest};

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
    let everywhere = sql::retire_principal_sessions("app-a", "principal-a");
    let retired = crate::run_batch(&fixture.first, &everywhere).await.unwrap();
    assert_eq!(retired[0], 2);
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

/// L1 (review 10): "sign out everywhere" also ends the open challenges of
/// the principal. A link that an attacker holds (a stolen mail) and a code
/// that is still in the mailbox no longer sign in; another principal's
/// challenge is untouched.
#[tokio::test]
async fn l1_sign_out_everywhere_ends_the_open_challenges_of_the_principal() {
    let fixture = Fixture::new("l1-everywhere").await;
    let policy = ChallengePolicy::default();
    let session = signed_in(&fixture, "principal-a").await;
    let stolen = ask(&fixture.first, "principal-a", policy).await;
    let page = confirm(&fixture.first, &stolen).await;
    let mailbox = ask(&fixture.first, "principal-a", policy).await;
    let stranger = ask(&fixture.first, "principal-b", policy).await;
    let everywhere = sql::retire_principal_sessions("app-a", "principal-a");
    let changes = run_batch(&fixture.first, &everywhere).await.unwrap();
    assert_eq!(changes, vec![1, 2]);
    assert!(!is_live(&fixture.first, &session).await);
    let link = redeem_and_rotate(&fixture.first, &keys(), link(&stolen, &page)).await;
    assert!(matches!(link, RedeemOutcome::Refused), "the stolen link");
    let right = code(&mailbox, mailbox.secrets.code().unwrap());
    let outcome = redeem_and_rotate(&fixture.first, &keys(), right).await;
    assert!(
        matches!(outcome, RedeemOutcome::Refused),
        "the mailbox code"
    );
    let other = code(&stranger, stranger.secrets.code().unwrap());
    let outcome = redeem_and_rotate(&fixture.first, &keys(), other).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
}

/// L1, the D1 order: a redemption that was proven before "sign out
/// everywhere" ran, but whose batch runs after it, loses its claim.
#[tokio::test]
async fn l1_a_redeem_batch_after_sign_out_everywhere_changes_nothing() {
    let fixture = Fixture::new("l1-in-flight").await;
    let issued = ask(&fixture.first, "principal-a", ChallengePolicy::default()).await;
    let now = now_unix_seconds();
    let pending = session_digest(issued.pending.token());
    let right = issued.secrets.code().unwrap();
    let reserve = sql::reserve_code("app-a", "sign-in", &pending, right, now).unwrap();
    let row = bound(reserve.statement())
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    let reservation = reserve.reserved(reserved_row(&row).unwrap()).unwrap();
    let Verdict::Proven(proposal) = evaluate(&keys(), reservation, now) else {
        panic!("the code is right");
    };
    let everywhere = sql::retire_principal_sessions("app-a", "principal-a");
    run_batch(&fixture.first, &everywhere).await.unwrap();
    let digest = session_digest(&crate::bearer::random_hex().unwrap());
    let rotation = SessionRotation {
        new_token_digest: &digest,
        new_csrf_state: &[1; 32],
        requested_expires_at: now + 600,
    };
    let batch = sql::redeem(proposal, &rotation);
    let changes = run_batch(&fixture.first, &batch.statements())
        .await
        .unwrap();
    assert_eq!(changes, vec![0, 0, 0]);
    assert_eq!(counts(&fixture.first, &issued).await.1, 0);
}
