//! The D3 defaults on real SQLite, issue supersession and token digests.

use super::*;
use crate::bearer::session_digest;
use crate::{RedeemOutcome, redeem_and_rotate};
use passwordless_auth::Refusal;

#[tokio::test]
async fn five_wrong_attempts_then_the_right_code_creates_no_session() {
    let fixture = Fixture::new("five-attempts").await;
    let now = now_unix_seconds();
    let (record, secrets) = issue(
        &keys(),
        ChallengePolicy::default(),
        "app-a",
        "principal-a",
        "sign-in",
        now,
    )
    .unwrap();
    insert_challenge(&fixture.first, &record).await.unwrap();
    let session = create_browser_session(&fixture.first, "app-a", "principal-a", true, now + 600)
        .await
        .unwrap();
    let wrong = if secrets.code() == "000000" {
        "000001"
    } else {
        "000000"
    };
    for expected in 1..=5 {
        let outcome = redeem_and_rotate(
            &fixture.first,
            &keys(),
            request(&record, Proof::Code(wrong), &session),
        )
        .await;
        assert!(
            matches!(outcome, RedeemOutcome::InvalidProof { attempts } if attempts == expected)
        );
    }
    for proof in [
        Proof::Code(secrets.code()),
        Proof::Link(secrets.link_token()),
    ] {
        let outcome =
            redeem_and_rotate(&fixture.second, &keys(), request(&record, proof, &session)).await;
        assert!(matches!(
            outcome,
            RedeemOutcome::Refused(Refusal::AttemptsExhausted)
        ));
    }
    assert_eq!(counts(&fixture.first, &record).await, (0, 1, 0));
}

#[tokio::test]
async fn a_new_challenge_supersedes_the_pending_one() {
    let fixture = Fixture::new("supersede").await;
    let (old, old_secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let (new, new_secrets) = issue(
        &keys(),
        ChallengePolicy::default(),
        "app-a",
        "principal-a",
        "sign-in",
        now_unix_seconds(),
    )
    .unwrap();
    insert_challenge(&fixture.first, &new).await.unwrap();
    let stale = redeem_and_rotate(
        &fixture.first,
        &keys(),
        request(&old, Proof::Code(old_secrets.code()), &session),
    )
    .await;
    assert!(matches!(stale, RedeemOutcome::Refused(Refusal::Consumed)));
    let fresh = redeem_and_rotate(
        &fixture.first,
        &keys(),
        request(&new, Proof::Code(new_secrets.code()), &session),
    )
    .await;
    assert!(matches!(fresh, RedeemOutcome::Authenticated(_)));
}

#[tokio::test]
async fn sessions_are_stored_only_as_token_digests() {
    let fixture = Fixture::new("digests").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let RedeemOutcome::Authenticated(bearer) = redeem_and_rotate(
        &fixture.first,
        &keys(),
        request(&record, Proof::Link(secrets.link_token()), &session),
    )
    .await
    else {
        panic!("the link signs in");
    };
    let rows: Vec<(Vec<u8>, Option<i64>)> =
        sqlx::query_as("SELECT token_digest, authenticated_at FROM browser_sessions ORDER BY id")
            .fetch_all(&fixture.first)
            .await
            .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, session_digest(session.token().as_bytes()));
    assert_eq!(rows[0].1, None, "the pending session is not signed in");
    assert_eq!(rows[1].0, session_digest(bearer.token().as_bytes()));
    assert!(rows[1].1.is_some(), "the new session is signed in");
    for (digest, _) in &rows {
        assert_ne!(digest.as_slice(), bearer.token().as_bytes());
        assert_ne!(digest.as_slice(), session.token().as_bytes());
    }
}

#[tokio::test]
async fn a_code_from_another_browser_is_refused() {
    let fixture = Fixture::new("binding").await;
    let (record, secrets, _asking_browser) = prepared(&fixture, Duration::from_secs(60)).await;
    let other_browser = create_browser_session(
        &fixture.first,
        "app-a",
        "principal-b",
        true,
        now_unix_seconds() + 600,
    )
    .await
    .unwrap();
    let outcome = redeem_and_rotate(
        &fixture.first,
        &keys(),
        request(&record, Proof::Code(secrets.code()), &other_browser),
    )
    .await;
    assert!(matches!(outcome, RedeemOutcome::AuthorizationDenied));
    let consumed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM passwordless_challenges WHERE consumed_at IS NOT NULL",
    )
    .fetch_one(&fixture.first)
    .await
    .unwrap();
    assert_eq!(consumed, 0);
}
