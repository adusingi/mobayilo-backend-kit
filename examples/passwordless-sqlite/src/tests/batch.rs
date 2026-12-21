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
async fn batch_redeem(pool: &SqlitePool, proposal: &ConsumeProposal) -> u64 {
    let new_digest = session_digest(&random_hex().unwrap());
    let csrf = [7_u8; 32];
    let rotation = SessionRotation {
        new_token_digest: &new_digest,
        new_csrf_state: &csrf,
        requested_expires_at: now_unix_seconds() + 600,
    };
    let changes = run_batch(pool, &sql::redeem(proposal, &rotation))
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
    let first = proven(&fixture.first, &issued, issued.secrets.code()).await;
    let second = proven(&fixture.second, &issued, issued.secrets.code()).await;
    let (first, second) = tokio::join!(
        batch_redeem(&fixture.first, &first),
        batch_redeem(&fixture.second, &second),
    );
    assert_eq!(first + second, 1);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}

#[tokio::test]
async fn a_replayed_redeem_batch_changes_nothing() {
    let fixture = Fixture::new("batch-stale").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let proposal = proven(&fixture.first, &issued, issued.secrets.code()).await;
    assert_eq!(batch_redeem(&fixture.first, &proposal).await, 1);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
    assert_eq!(batch_redeem(&fixture.first, &proposal).await, 0);
    assert_eq!(counts(&fixture.first, &issued).await, (1, 1, 1));
}

#[tokio::test]
async fn eight_parallel_redemptions_of_one_challenge_create_one_session() {
    let fixture = Fixture::new("eight-way").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let attempt = |index: usize| {
        let pool = if index.is_multiple_of(2) {
            &fixture.first
        } else {
            &fixture.second
        };
        let request = if index.is_multiple_of(3) {
            link(&issued, "principal-a")
        } else {
            code(&issued, issued.secrets.code())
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
