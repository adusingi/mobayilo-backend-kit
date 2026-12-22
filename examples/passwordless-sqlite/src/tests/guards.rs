//! A5 (review 08): tests that kill the SQL-guard mutations that no other
//! test caught.

use super::*;
use crate::redeem::reserved_row;
use crate::store::bound;
use crate::{RedeemOutcome, redeem_and_rotate, run_batch};
use passwordless_auth::sql::{self, LinkConfirmation, SessionRotation};
use passwordless_auth::{Verdict, evaluate, session_digest};

/// Moves the challenge of `issued` into the past: it expired 10 s ago.
async fn expire(pool: &SqlitePool, issued: &Issued) {
    sqlx::query("UPDATE passwordless_challenges SET expires_at = ? WHERE identifier = ?")
        .bind(now_unix_seconds() - 10)
        .bind(issued.record.identifier())
        .execute(pool)
        .await
        .unwrap();
}

/// Kills the mutation `session_digest = ?2` → `?2 IS NOT NULL` in
/// `SUPERSEDE_CHALLENGES`: a browser that asks again must not cancel the
/// open challenge of another browser.
#[tokio::test]
async fn a5_asking_again_supersedes_only_the_same_browsers_challenge() {
    let fixture = Fixture::new("a5-supersede").await;
    let policy = ChallengePolicy::default();
    let owner = ask(&fixture.first, "victim@example.com", policy).await;
    let other = ask(&fixture.first, "victim@example.com", policy).await;
    let again = issue_challenge(
        &fixture.first,
        &keys(),
        &IssueRequest {
            app: "app-a",
            principal: "victim@example.com",
            purpose: "sign-in",
            policy,
            limits: SendLimits::new(100, 100, 100, 100, 100, 100).unwrap(),
            address: "victim@example.com",
            client: "client-2",
            network: "client-2",
            previous_pending_token: Some(other.pending.token()),
            now: now_unix_seconds(),
        },
    )
    .await;
    assert!(again.is_ok());
    let outcome = redeem_and_rotate(
        &fixture.first,
        &keys(),
        code(&owner, owner.secrets.code().unwrap()),
    )
    .await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
}

/// Kills the removal of `expires_at > ?` from `CONSUME_CHALLENGE`: a
/// redeem batch on an expired challenge gives no row and no session.
#[tokio::test]
async fn a5_a_redeem_batch_on_an_expired_challenge_changes_nothing() {
    let fixture = Fixture::new("a5-consume").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let now = now_unix_seconds();
    let pending = session_digest(issued.pending.token());
    let reserve = sql::reserve_code(
        "app-a",
        "sign-in",
        &pending,
        issued.secrets.code().unwrap(),
        now,
    )
    .unwrap();
    let row = bound(reserve.statement())
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    let reservation = reserve.reserved(reserved_row(&row).unwrap()).unwrap();
    let Verdict::Proven(proposal) = evaluate(&keys(), reservation, now) else {
        panic!("the code is right");
    };
    expire(&fixture.first, &issued).await;
    let digest = session_digest(&random_hex().unwrap());
    let rotation = SessionRotation {
        new_token_digest: &digest,
        new_csrf_state: &[1; 32],
        lifetime: ten_minutes(),
    };
    let changes = run_batch(
        &fixture.first,
        &sql::redeem(proposal, &rotation).statements(),
    )
    .await
    .unwrap();
    assert_eq!(changes, vec![0, 0, 0]);
    assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
}

/// Kills the removal of `expires_at > ?` from `RESERVE_LINK_ATTEMPT`: an
/// expired link reserves nothing and counts no attempt.
#[tokio::test]
async fn a5_an_expired_link_reserves_nothing_and_counts_no_attempt() {
    let fixture = Fixture::new("a5-link").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let page = confirm(&fixture.first, &issued).await;
    expire(&fixture.first, &issued).await;
    let token = issued.secrets.link_token();
    let cookie = page.set_cookie.split(';').next().unwrap();
    let body = form(&issued, token, &page.principal, &page.nonce);
    let confirmation = LinkConfirmation::from_post("POST", Some(cookie), &body).unwrap();
    let reserve = sql::reserve_link("app-a", "sign-in", &confirmation, now_unix_seconds()).unwrap();
    let row = bound(reserve.statement())
        .fetch_optional(&fixture.first)
        .await
        .unwrap();
    assert!(row.is_none());
    assert_eq!(link_attempts(&fixture.first, &issued).await, 0);
}

/// N1 (review 08): a row read with a plain `SELECT` (here with the marker
/// that an earlier reservation stored) is not a reservation: the new
/// reservation's marker differs, so nothing is compared and no attempt is
/// counted. Forging one needs a deliberate copy of the bound marker.
#[tokio::test]
async fn n1_a_row_from_a_plain_select_is_not_a_reservation() {
    let fixture = Fixture::new("n1").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let wrong = wrong_code(issued.secrets.code().unwrap(), 0);
    let wrong_try = code(&issued, &wrong);
    assert!(matches!(
        redeem_and_rotate(&fixture.first, &keys(), wrong_try).await,
        RedeemOutcome::Refused
    ));
    let row = sqlx::query(
        "SELECT identifier, principal, code_digest AS digest, expires_at, attempts, \
         attempt_limit, reservation FROM passwordless_challenges",
    )
    .fetch_one(&fixture.first)
    .await
    .unwrap();
    let pending = session_digest(issued.pending.token());
    let right = issued.secrets.code().unwrap();
    let reserve = sql::reserve_code("app-a", "sign-in", &pending, right, now_unix_seconds());
    let forged = reserve.unwrap().reserved(reserved_row(&row).unwrap());
    assert!(forged.is_err());
    assert_eq!(
        attempts(&fixture.first, &issued).await,
        1,
        "only the wrong try"
    );
}

/// Kills the removal of `expires_at > ?4` from `RESERVE_CODE_ATTEMPT`
/// (review 12, N4): the reservation itself refuses an expired challenge,
/// before `evaluate` or the claim see it, and counts no attempt.
#[tokio::test]
async fn n4_a_code_reservation_on_an_expired_challenge_returns_no_row() {
    let fixture = Fixture::new("n4-reserve-expiry").await;
    let issued = ask(
        &fixture.first,
        "victim@example.com",
        ChallengePolicy::default(),
    )
    .await;
    expire(&fixture.first, &issued).await;
    let pending = session_digest(issued.pending.token());
    let right = issued.secrets.code().unwrap();
    let reserve = sql::reserve_code("app-a", "sign-in", &pending, right, now_unix_seconds());
    let reserve = reserve.unwrap();
    let row = bound(reserve.statement())
        .fetch_optional(&fixture.first)
        .await
        .unwrap();
    assert!(row.is_none(), "an expired challenge reserves nothing");
    assert_eq!(attempts(&fixture.first, &issued).await, 0);
}
