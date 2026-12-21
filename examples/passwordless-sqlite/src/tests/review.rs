//! The findings of security review 04 that are not about parallel guesses:
//! M1 (browser binding per challenge) and L1 (session lifetime); and L2 of
//! review 10 (a session lifetime in milliseconds).

use super::*;
use crate::{RedeemOutcome, confirm_page, redeem_and_rotate};
use passwordless_auth::MAX_SESSION_LIFETIME;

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
    let stolen = victim.secrets.code().unwrap();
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
    for unconfirmed in ["", "principal-b"] {
        let page = confirm(&fixture.first, &issued).await;
        assert_eq!(page.principal, "principal-a");
        let request = posted(&issued, unconfirmed, &page.nonce, &page.nonce);
        let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    assert_eq!(
        link_attempts(&fixture.first, &issued).await,
        0,
        "never compared"
    );
    let page = confirm(&fixture.first, &issued).await;
    let confirmed = redeem_and_rotate(&fixture.first, &keys(), link(&issued, &page)).await;
    assert!(matches!(confirmed, RedeemOutcome::Authenticated(_)));
    let (id, token) = (issued.record.identifier(), issued.secrets.link_token());
    let now = now_unix_seconds();
    let after = confirm_page(&fixture.first, "app-a", "sign-in", id, token, now).await;
    assert!(after.is_none(), "a used link shows no address");
}

/// A1 (review 08): login CSRF. The attacker asks for a link for his own
/// address and opens its confirm page himself, so he knows the id, the
/// token, the principal and his own nonce. The victim's browser then
/// posts these fields cross-site. It carries no `SameSite=Lax` cookie, so
/// nothing is reserved. If he first made the victim's browser open the
/// page (a top-level `GET` sets her cookie), he still cannot post her
/// nonce: he cannot read her page.
#[tokio::test]
async fn a1_a_forged_confirm_post_reserves_nothing() {
    let fixture = Fixture::new("a1").await;
    let policy = ChallengePolicy::default();
    let attacker = ask(&fixture.first, "attacker@example.com", policy).await;
    let his = confirm(&fixture.first, &attacker).await;
    let who = his.principal.as_str();
    let forged = [
        posted(&attacker, who, "", &his.nonce),
        posted(&attacker, who, "", ""),
    ];
    for request in forged {
        let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    let hers = confirm(&fixture.first, &attacker).await;
    let forged = [
        posted(&attacker, who, &hers.nonce, &his.nonce),
        posted(&attacker, who, "", &his.nonce),
        posted(&attacker, who, &his.nonce, &his.nonce),
    ];
    for request in forged {
        let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    assert_eq!(link_attempts(&fixture.first, &attacker).await, 0);
    assert_eq!(counts(&fixture.first, &attacker).await, (0, 0, 0));
    // The page that the browser opened itself works, once.
    let own = redeem_and_rotate(&fixture.first, &keys(), link(&attacker, &hers)).await;
    assert!(matches!(own, RedeemOutcome::Authenticated(_)));
}

/// N2 (review 08): someone who has only the challenge id (for example from
/// a log that keeps `id=` and drops `token=`) cannot open the confirm page,
/// see the principal or reserve anything. And wrong link tokens, even from
/// a valid confirm page, use up only the link attempts: the code of the
/// browser that asked still works.
#[tokio::test]
async fn n2_link_guesses_by_identifier_do_not_use_up_the_code() {
    let fixture = Fixture::new("n2").await;
    let issued = ask(&fixture.first, "principal-a", ChallengePolicy::default()).await;
    let (id, now) = (issued.record.identifier(), now_unix_seconds());
    let wrong = "0".repeat(64);
    let stranger = confirm_page(&fixture.first, "app-a", "sign-in", id, &wrong, now).await;
    assert!(stranger.is_none(), "the id alone opens no confirm page");
    for _ in 0..5 {
        let page = confirm(&fixture.first, &issued).await;
        let mut request = link(&issued, &page);
        if let Presented::Link { token, .. } = &mut request.presented {
            *token = &wrong;
        }
        let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    assert_eq!(link_attempts(&fixture.first, &issued).await, 5);
    assert_eq!(attempts(&fixture.first, &issued).await, 0);
    let token = issued.secrets.link_token();
    let used_up = confirm_page(&fixture.first, "app-a", "sign-in", id, token, now).await;
    assert!(used_up.is_none(), "a used-up link opens no confirm page");
    let owner = code(&issued, issued.secrets.code().unwrap());
    let outcome = redeem_and_rotate(&fixture.first, &keys(), owner).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
}

/// L1: the signed-in session lasts as long as the host asks, although the
/// pending cookie (the challenge) lives only 60 seconds.
#[tokio::test]
async fn l1_the_signed_in_session_is_not_capped_by_the_pending_session() {
    let fixture = Fixture::new("l1").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let wanted = 30 * 86_400;
    let mut request = code(&issued, issued.secrets.code().unwrap());
    request.session_lifetime = SessionLifetime::new(Duration::from_secs(wanted)).unwrap();
    let before = now_unix_seconds();
    let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
    let expires: i64 = sqlx::query_scalar("SELECT expires_at FROM browser_sessions")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    let wanted = i64::try_from(wanted).unwrap();
    assert!((before + wanted..=now_unix_seconds() + wanted).contains(&expires));
    assert!(issued.record.expires_at() < now_unix_seconds() + 61);
}

/// L2 (review 10): a session lifetime that a host computed in milliseconds
/// is refused, and the longest one still ends: the database adds the
/// lifetime to its own clock, and housekeeping deletes the row later.
#[tokio::test]
async fn l2_a_session_lifetime_in_milliseconds_is_refused_and_every_session_ends() {
    let thirty_days_in_ms = 30 * 86_400 * 1_000;
    let millis = SessionLifetime::new(Duration::from_secs(thirty_days_in_ms));
    assert!(millis.is_err(), "30 days in ms is above the maximum");
    assert!(SessionLifetime::new(Duration::ZERO).is_err());
    let fixture = Fixture::new("l2").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let mut request = code(&issued, issued.secrets.code().unwrap());
    request.session_lifetime = SessionLifetime::new(MAX_SESSION_LIFETIME).unwrap();
    let outcome = redeem_and_rotate(&fixture.first, &keys(), request).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
    let max = i64::try_from(MAX_SESSION_LIFETIME.as_secs()).unwrap();
    let expires: i64 = sqlx::query_scalar("SELECT expires_at FROM browser_sessions")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    assert!(expires <= now_unix_seconds() + max);
    let later = now_unix_seconds() + max + 2 * 86_400;
    crate::run_batch(
        &fixture.first,
        &passwordless_auth::sql::prune(later).unwrap(),
    )
    .await
    .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM browser_sessions")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    assert_eq!(left, 0, "pruned once it expired");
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
    crate::run_batch(&fixture.first, &passwordless_auth::sql::prune(now).unwrap())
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
