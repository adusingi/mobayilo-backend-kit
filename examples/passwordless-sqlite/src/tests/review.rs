//! The findings of security review 04 that are not about parallel guesses:
//! M1 (browser binding per challenge) and L1 (session lifetime).

use super::*;
use crate::{RedeemOutcome, link_target, redeem_and_rotate};

/// M1: the attacker asked for the victim's address from his own browser and
/// kept the pending cookie. The victim then asked from hers. The victim's
/// code with the attacker's cookie must not sign in, and is never compared
/// with the victim's challenge.
#[tokio::test]
async fn m1_the_code_works_only_in_the_browser_that_asked_for_it() {
    let fixture = Fixture::new("m1").await;
    let policy = ChallengePolicy::default();
    let attacker = ask(&fixture.first, "victim@example.com", policy).await;
    let victim = ask(&fixture.first, "victim@example.com", policy).await;
    let stolen = victim.secrets.code();
    let outcome = redeem_and_rotate(
        &fixture.first,
        &keys(),
        with_browser(attacker.pending.token(), stolen),
    )
    .await;
    assert!(matches!(outcome, RedeemOutcome::Refused));
    assert_eq!(attempts(&fixture.first, &victim).await, 0, "never compared");
    assert_eq!(counts(&fixture.first, &victim).await, (0, 0, 0));
    // The attacker's request did not cancel the victim's code.
    let own = redeem_and_rotate(&fixture.first, &keys(), code(&victim, stolen)).await;
    assert!(matches!(own, RedeemOutcome::Authenticated(_)));
}

/// M1, the link rule: a link works in any browser, but only through the
/// confirm step, which must show the address; a request that does not carry
/// the shown address reserves nothing.
#[tokio::test]
async fn m1_a_link_in_another_browser_needs_the_confirmed_address() {
    let fixture = Fixture::new("m1-link").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let now = now_unix_seconds();
    let id = issued.record.identifier();
    let shown = link_target(&fixture.first, "app-a", "sign-in", id, now).await;
    assert_eq!(shown.as_deref(), Some("principal-a"));
    for unconfirmed in ["", "principal-b"] {
        let outcome = redeem_and_rotate(&fixture.first, &keys(), link(&issued, unconfirmed)).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    assert_eq!(
        link_attempts(&fixture.first, &issued).await,
        0,
        "never compared"
    );
    let confirmed = redeem_and_rotate(&fixture.first, &keys(), link(&issued, "principal-a")).await;
    assert!(matches!(confirmed, RedeemOutcome::Authenticated(_)));
    let after = link_target(&fixture.first, "app-a", "sign-in", id, now).await;
    assert_eq!(after, None, "a used link shows no address");
}

/// N2 (review 08): someone who has only the challenge id (for example from
/// a log that keeps `id=` and drops `token=`) uses up the link attempts,
/// but the code of the browser that asked still works.
#[tokio::test]
async fn n2_link_guesses_by_identifier_do_not_use_up_the_code() {
    let fixture = Fixture::new("n2").await;
    let issued = ask(&fixture.first, "principal-a", ChallengePolicy::default()).await;
    let wrong = "0".repeat(64);
    for _ in 0..6 {
        let mut request = link(&issued, "principal-a");
        if let Presented::Link { token, .. } = &mut request.presented {
            *token = &wrong;
        }
        let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    assert_eq!(link_attempts(&fixture.first, &issued).await, 5);
    assert_eq!(attempts(&fixture.first, &issued).await, 0);
    let owner = code(&issued, issued.secrets.code());
    let outcome = redeem_and_rotate(&fixture.first, &keys(), owner).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
}

/// L1: the signed-in session lasts as long as the host asks, although the
/// pending cookie (the challenge) lives only 60 seconds.
#[tokio::test]
async fn l1_the_signed_in_session_is_not_capped_by_the_pending_session() {
    let fixture = Fixture::new("l1").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let wanted = now_unix_seconds() + 30 * 86_400;
    let mut request = code(&issued, issued.secrets.code());
    request.requested_session_expires_at = wanted;
    let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
    let expires: i64 = sqlx::query_scalar("SELECT expires_at FROM browser_sessions")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    assert_eq!(expires, wanted);
    assert!(issued.record.expires_at() < now_unix_seconds() + 61);
}

/// Inserts a signed-in session row with the given expiry and retirement.
async fn session_row(pool: &SqlitePool, byte: u8, expires_at: i64, retired_at: Option<i64>) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO browser_sessions (app, principal, token_digest, csrf_state, authorized, \
         expires_at, retired_at, authenticated_at) VALUES ('app-a', 'p', ?1, ?1, 1, ?2, ?3, 0) \
         RETURNING id",
    )
    .bind(vec![byte; 32])
    .bind(expires_at)
    .bind(retired_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// L3: housekeeping deletes expired and retired sessions (and their causes,
/// first, because of the foreign key) and keeps live ones.
#[tokio::test]
async fn l3_prune_deletes_dead_sessions_and_their_causes() {
    let fixture = Fixture::new("l3").await;
    let now = now_unix_seconds();
    let long_ago = now - 3 * 86_400;
    let expired = session_row(&fixture.first, 1, long_ago, None).await;
    session_row(&fixture.first, 2, now + 86_400, Some(long_ago)).await;
    let live = session_row(&fixture.first, 3, now + 86_400, None).await;
    for (challenge, session) in [("c-expired", expired), ("c-live", live)] {
        sqlx::query("INSERT INTO authentication_causes VALUES ('app-a', ?, ?)")
            .bind(challenge)
            .bind(session)
            .execute(&fixture.first)
            .await
            .unwrap();
    }
    crate::run_batch(&fixture.first, &passwordless_auth::sql::prune(now))
        .await
        .unwrap();
    let left: Vec<i64> = sqlx::query_scalar("SELECT id FROM browser_sessions")
        .fetch_all(&fixture.first)
        .await
        .unwrap();
    assert_eq!(left, vec![live]);
    let causes: Vec<i64> = sqlx::query_scalar("SELECT session_id FROM authentication_causes")
        .fetch_all(&fixture.first)
        .await
        .unwrap();
    assert_eq!(causes, vec![live]);
}
