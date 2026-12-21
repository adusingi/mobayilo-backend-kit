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
    assert_eq!(attempts(&fixture.first, &issued).await, 0, "never compared");
    let confirmed = redeem_and_rotate(&fixture.first, &keys(), link(&issued, "principal-a")).await;
    assert!(matches!(confirmed, RedeemOutcome::Authenticated(_)));
    let after = link_target(&fixture.first, "app-a", "sign-in", id, now).await;
    assert_eq!(after, None, "a used link shows no address");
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
