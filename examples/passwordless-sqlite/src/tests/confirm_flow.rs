//! L3 and N5 (review 10): the confirm `POST` reads the nonce of the cookie
//! only from the `Cookie` header, the `POST` cannot open the confirm page
//! again, and two open links in one browser do not break each other.

use super::*;
use crate::{RedeemOutcome, redeem_and_rotate};

/// The review's misuse, on the new API. The attacker opened his own link
/// and knows its id, token, principal and nonce. The victim's browser posts
/// them cross-site, so it sends no confirm cookie. A host that hands the
/// form body (or the bare nonce) where the `Cookie` header goes, or that
/// opens the confirm page again in the `POST` handler, signs no one in.
#[tokio::test]
async fn l3_a_host_that_takes_the_nonce_from_the_form_signs_no_one_in() {
    let fixture = Fixture::new("l3").await;
    let attacker = ask(
        &fixture.first,
        "attacker@example.com",
        ChallengePolicy::default(),
    )
    .await;
    let his = confirm(&fixture.first, &attacker).await;
    let body = form(
        &attacker,
        attacker.secrets.link_token(),
        &his.principal,
        &his.nonce,
    );
    for header in [
        body.clone(),
        his.nonce.clone(),
        format!("nonce={}", his.nonce),
    ] {
        let misuse = link_post(Some(header), body.clone());
        let outcome = redeem_and_rotate(&fixture.first, &keys(), misuse).await;
        assert!(matches!(outcome, RedeemOutcome::Refused));
    }
    // The POST handler "checks the link" by opening the page again.
    let query = format!(
        "id={}&token={}",
        attacker.record.identifier(),
        attacker.secrets.link_token()
    );
    let now = now_unix_seconds();
    let reopened = crate::confirm_page(&fixture.first, "app-a", "sign-in", "POST", &query, now);
    assert!(reopened.await.is_none(), "only a GET opens the page");
    // A confirm POST that arrives as a GET is refused too.
    let mut as_get = link(&attacker, &his);
    if let Presented::Link { method, .. } = &mut as_get.presented {
        *method = "GET";
    }
    let outcome = redeem_and_rotate(&fixture.first, &keys(), as_get).await;
    assert!(matches!(outcome, RedeemOutcome::Refused));
    assert_eq!(link_attempts(&fixture.first, &attacker).await, 0);
    assert_eq!(counts(&fixture.first, &attacker).await, (0, 0, 0));
    // His own browser, with its own cookie, still works once.
    let own = redeem_and_rotate(&fixture.first, &keys(), link(&attacker, &his)).await;
    assert!(matches!(own, RedeemOutcome::Authenticated(_)));
}

/// N5: the victim has her confirm page open. The attacker forces a
/// top-level `GET` of his own link in her browser, which sets his confirm
/// cookie there. Each challenge has its own cookie, so her `POST` still
/// carries her nonce and signs her in.
#[tokio::test]
async fn n5_a_forced_confirm_page_does_not_break_the_open_one() {
    let fixture = Fixture::new("n5").await;
    let policy = ChallengePolicy::default();
    let victim = ask(&fixture.first, "victim@example.com", policy).await;
    let attacker = ask(&fixture.first, "attacker@example.com", policy).await;
    let hers = confirm(&fixture.first, &victim).await;
    let forced = confirm(&fixture.first, &attacker).await;
    let pair = |page: &ConfirmPage| page.set_cookie.split(';').next().unwrap().to_owned();
    let header = format!("{}; {}", pair(&hers), pair(&forced));
    let body = form(
        &victim,
        victim.secrets.link_token(),
        &hers.principal,
        &hers.nonce,
    );
    let outcome = redeem_and_rotate(&fixture.first, &keys(), link_post(Some(header), body)).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
}

/// N5 (review 12): the confirm cookie lives as long as its challenge, so
/// the page of a one-hour challenge still works after ten minutes.
#[tokio::test]
async fn n5_the_confirm_cookie_lives_as_long_as_its_challenge() {
    let fixture = Fixture::new("n5-cookie").await;
    let hour = Duration::from_secs(3_600);
    let issued = prepared(&fixture, hour).await;
    let page = confirm(&fixture.first, &issued).await;
    let max_age: i64 = page
        .set_cookie
        .split("Max-Age=")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!((3_590..=3_600).contains(&max_age), "{max_age}");
}
