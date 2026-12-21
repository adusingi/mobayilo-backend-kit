//! The D1 form: the four redeem statements as one batch with no branch.

use super::*;
use crate::bearer::session_digest;
use crate::{RedeemOutcome, redeem_and_rotate, run_batch};
use passwordless_auth::sql::{self, SessionRotation};
use passwordless_auth::{Transition, evaluate};

/// One D1-style redemption: evaluate, then run the redeem batch. Returns the
/// changed-row count of the claim (step 1).
async fn batch_redeem(
    pool: &SqlitePool,
    record: &ChallengeRecord,
    proof: Proof<'_>,
    session: &SessionBearer,
) -> u64 {
    let now = now_unix_seconds();
    let Transition::Proven(proposal) = evaluate(
        &keys(),
        record,
        "app-a",
        "sign-in",
        record.identifier(),
        proof,
        now,
    ) else {
        panic!("the proof is right");
    };
    let new_token = random_hex().unwrap();
    let new_digest = session_digest(new_token.as_bytes());
    let current = session_digest(session.token().as_bytes());
    let csrf = [7_u8; 32];
    let rotation = SessionRotation {
        current_token_digest: &current,
        new_token_digest: &new_digest,
        new_csrf_state: &csrf,
        requested_expires_at: now + 600,
    };
    let changes = run_batch(pool, &sql::redeem(record, &proposal, &rotation))
        .await
        .unwrap();
    assert_eq!(changes.len(), 4);
    let claimed = changes[0];
    assert_eq!(changes, vec![claimed; 4], "steps 2 to 4 follow the claim");
    claimed
}

#[tokio::test]
async fn parallel_batches_of_code_and_link_create_one_session() {
    let fixture = Fixture::new("batch-race").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let (first, second) = tokio::join!(
        batch_redeem(
            &fixture.first,
            &record,
            Proof::Code(secrets.code()),
            &session
        ),
        batch_redeem(
            &fixture.second,
            &record,
            Proof::Link(secrets.link_token()),
            &session
        ),
    );
    assert_eq!(first + second, 1);
    assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
}

#[tokio::test]
async fn a_batch_with_a_stale_read_changes_nothing() {
    let fixture = Fixture::new("batch-stale").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    // `record` is the row as read before both batches: revision 0.
    let code = Proof::Code(secrets.code());
    assert_eq!(
        batch_redeem(&fixture.first, &record, code, &session).await,
        1
    );
    assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
    assert_eq!(
        batch_redeem(&fixture.first, &record, code, &session).await,
        0
    );
    assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
}

#[tokio::test]
async fn eight_parallel_redemptions_of_one_challenge_create_one_session() {
    let fixture = Fixture::new("eight-way").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let key = keys();
    let attempt = |index: usize| {
        let pool = if index.is_multiple_of(2) {
            &fixture.first
        } else {
            &fixture.second
        };
        let proof = if index.is_multiple_of(3) {
            Proof::Link(secrets.link_token())
        } else {
            Proof::Code(secrets.code())
        };
        redeem_and_rotate(pool, &key, request(&record, proof, &session))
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
        .filter(|outcome| matches!(outcome, RedeemOutcome::Authenticated(_)))
        .count();
    assert_eq!(signed_in, 1);
    assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
}
