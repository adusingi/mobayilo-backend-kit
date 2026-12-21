//! The D3 defaults on real SQLite, issue supersession and token digests.

use super::*;
use crate::{RedeemOutcome, redeem_and_rotate};
use passwordless_auth::session_digest;

/// Five wrong codes use up the code; the right code is then refused. The
/// link has its own five attempts (review 08, N2), so it still works.
#[tokio::test]
async fn five_wrong_attempts_then_the_right_code_creates_no_session() {
    let fixture = Fixture::new("five-attempts").await;
    let issued = ask(&fixture.first, "principal-a", ChallengePolicy::default()).await;
    let wrong = wrong_code(issued.secrets.code().unwrap(), 0);
    for expected in 1..=5 {
        let outcome = redeem_and_rotate(&fixture.first, &keys(), code(&issued, &wrong)).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
        assert_eq!(attempts(&fixture.first, &issued).await, expected);
    }
    let right = code(&issued, issued.secrets.code().unwrap());
    let outcome = redeem_and_rotate(&fixture.second, &keys(), right).await;
    assert!(matches!(outcome, RedeemOutcome::Refused));
    assert_eq!(attempts(&fixture.first, &issued).await, 5);
    assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
    let page = confirm(&fixture.second, &issued).await;
    let link = redeem_and_rotate(&fixture.second, &keys(), link(&issued, &page)).await;
    assert!(matches!(link, RedeemOutcome::Authenticated(_)));
}

#[tokio::test]
async fn asking_again_from_the_same_browser_supersedes_its_challenge() {
    let fixture = Fixture::new("supersede").await;
    let old = prepared(&fixture, Duration::from_secs(60)).await;
    let new = issue_challenge(
        &fixture.first,
        &keys(),
        &IssueRequest {
            app: "app-a",
            principal: "principal-a",
            purpose: "sign-in",
            policy: ChallengePolicy::default(),
            limits: SendLimits::default(),
            address: "principal-a",
            client: "client-1",
            previous_pending_token: Some(old.pending.token()),
            now: now_unix_seconds(),
        },
    )
    .await
    .ok()
    .unwrap();
    let (id, token) = (old.record.identifier(), old.secrets.link_token());
    let now = now_unix_seconds();
    let stale_page = confirm_page(&fixture.first, "app-a", "sign-in", id, token, now).await;
    assert!(
        stale_page.is_none(),
        "a superseded link opens no confirm page"
    );
    let nonce = random_hex().unwrap();
    let stale = redeem_and_rotate(
        &fixture.first,
        &keys(),
        posted(&old, "principal-a", &nonce, &nonce),
    )
    .await;
    assert!(matches!(stale, RedeemOutcome::Refused));
    let fresh = redeem_and_rotate(
        &fixture.first,
        &keys(),
        code(&new, new.secrets.code().unwrap()),
    )
    .await;
    assert!(matches!(fresh, RedeemOutcome::Authenticated(_)));
}

#[tokio::test]
async fn sessions_and_pending_cookies_are_stored_only_as_token_digests() {
    let fixture = Fixture::new("digests").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let RedeemOutcome::Authenticated(bearer) = redeem_and_rotate(
        &fixture.first,
        &keys(),
        link(&issued, &confirm(&fixture.first, &issued).await),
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
    assert_eq!(
        rows.len(),
        1,
        "no pending row: the challenge is the pending session"
    );
    assert_eq!(rows[0].0, session_digest(bearer.token()));
    assert!(rows[0].1.is_some(), "the new session is signed in");
    assert_ne!(rows[0].0.as_slice(), bearer.token().as_bytes());
    let pending: Vec<u8> = sqlx::query_scalar("SELECT session_digest FROM passwordless_challenges")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    assert_eq!(pending, session_digest(issued.pending.token()));
    assert_ne!(pending.as_slice(), issued.pending.token().as_bytes());
}

#[tokio::test]
async fn a_code_from_another_browser_is_refused_without_a_comparison() {
    let fixture = Fixture::new("binding").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let other_browser = ask(&fixture.first, "principal-b", ChallengePolicy::default()).await;
    let outcome = redeem_and_rotate(
        &fixture.first,
        &keys(),
        with_browser(
            other_browser.pending.token(),
            issued.secrets.code().unwrap(),
        ),
    )
    .await;
    assert!(matches!(outcome, RedeemOutcome::Refused));
    assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
    assert_eq!(attempts(&fixture.first, &issued).await, 0, "never compared");
}
