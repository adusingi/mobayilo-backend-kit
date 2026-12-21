//! The D1 form: reserve (one statement), compare, then the redeem batch.

use super::*;
use crate::redeem::reserved_row;
use crate::run_batch;
use crate::store::bound;
use passwordless_auth::sql::{self, SessionRotation};
use passwordless_auth::{ConsumeProposal, Verdict, evaluate, session_digest};

/// Reserves one attempt for `issued`'s code and compares it.
async fn proven(pool: &SqlitePool, issued: &Issued, proof: &str) -> ConsumeProposal {
    let now = now_unix_seconds();
    let pending = session_digest(issued.pending.token());
    let reserve = sql::reserve_code("app-a", "sign-in", &pending, proof, now).unwrap();
    let row = bound(reserve.statement()).fetch_one(pool).await.unwrap();
    let reservation = reserve.reserved(reserved_row(&row).unwrap()).unwrap();
    let Verdict::Proven(proposal) = evaluate(&keys(), reservation, now) else {
        panic!("the proof is right");
    };
    proposal
}

/// Runs the redeem batch of `proposal`. Returns the claim's row count.
async fn batch_redeem(pool: &SqlitePool, proposal: ConsumeProposal) -> u64 {
    let new_digest = session_digest(&random_hex().unwrap());
    let csrf = [7_u8; 32];
    let rotation = SessionRotation {
        new_token_digest: &new_digest,
        new_csrf_state: &csrf,
        requested_expires_at: now_unix_seconds() + 600,
    };
    let changes = run_batch(pool, &sql::redeem(proposal, &rotation).statements())
        .await
        .unwrap();
    assert_eq!(changes.len(), 3);
    let claimed = changes[0];
    assert_eq!(changes, vec![claimed; 3], "steps 2 and 3 follow the claim");
    claimed
}

#[tokio::test]
async fn parallel_batches_of_two_proven_reservations_create_one_session() {
    let fixture = Fixture::new("batch-race").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    // Both requests reserved and were proven before either batch ran.
    let first = proven(&fixture.first, &issued, issued.secrets.code().unwrap()).await;
    let second = proven(&fixture.second, &issued, issued.secrets.code().unwrap()).await;
    let (first, second) = tokio::join!(
        batch_redeem(&fixture.first, first),
        batch_redeem(&fixture.second, second),
    );
    assert_eq!(first + second, 1);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}

/// One proposal builds one batch (the type takes it by value). Running that
/// same batch a second time is refused and changes nothing.
#[tokio::test]
async fn a_replayed_redeem_batch_changes_nothing() {
    let fixture = Fixture::new("batch-stale").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let proposal = proven(&fixture.first, &issued, issued.secrets.code().unwrap()).await;
    let digest = session_digest(&random_hex().unwrap());
    let rotation = SessionRotation {
        new_token_digest: &digest,
        new_csrf_state: &[7; 32],
        requested_expires_at: now_unix_seconds() + 600,
    };
    let batch = sql::redeem(proposal, &rotation);
    let first = run_batch(&fixture.first, &batch.statements()).await;
    assert_eq!(first.unwrap(), vec![1, 1, 1]);
    let replay = run_batch(&fixture.first, &batch.statements()).await;
    assert!(
        replay.map_or(true, |changes| changes[0] == 0),
        "no second claim"
    );
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}

/// A3 (review 08): the claim checks the expiry with the time of the batch,
/// not of the comparison. A batch that runs after the expiry (a retry, a
/// queue) signs nobody in.
#[tokio::test]
async fn a3_a_late_redeem_batch_is_refused_at_the_time_of_the_batch() {
    let fixture = Fixture::new("batch-late").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let compared_at = now_unix_seconds();
    let proposal = proven(&fixture.first, &issued, issued.secrets.code().unwrap()).await;
    // The challenge now expires one second after the comparison; the batch
    // runs once that second is over.
    sqlx::query("UPDATE passwordless_challenges SET expires_at = ?")
        .bind(compared_at + 1)
        .execute(&fixture.first)
        .await
        .unwrap();
    while now_unix_seconds() <= compared_at + 1 {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(batch_redeem(&fixture.first, proposal).await, 0);
    assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
}

#[tokio::test]
async fn eight_parallel_redemptions_of_one_challenge_create_one_session() {
    let fixture = Fixture::new("eight-way").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let page = confirm(&fixture.first, &issued).await;
    let attempt = |index: usize| {
        let pool = if index.is_multiple_of(2) {
            &fixture.first
        } else {
            &fixture.second
        };
        let request = if index.is_multiple_of(3) {
            link(&issued, &page)
        } else {
            code(&issued, issued.secrets.code().unwrap())
        };
        crate::redeem_and_rotate(pool, &key, request)
    };
    let (a, b, c, d, e, f, g, h) = tokio::join!(
        attempt(0),
        attempt(1),
        attempt(2),
        attempt(3),
        attempt(4),
        attempt(5),
        attempt(6),
        attempt(7)
    );
    let outcomes = [a, b, c, d, e, f, g, h];
    let signed_in = outcomes
        .iter()
        .filter(|outcome| matches!(outcome, crate::RedeemOutcome::Authenticated(_)))
        .count();
    assert_eq!(signed_in, 1);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}
