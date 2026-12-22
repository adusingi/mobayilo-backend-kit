//! The two routes of the sign-in link: the confirm page and its `POST`,
//! and a real confirmation for them.

use crate::{ADDRESS, APP, NOW, keys, marker, redeem};
use passwordless_auth::sql::{self, LinkConfirmation};
use passwordless_auth::{ChallengePolicy, ReservedRow, SendDecision, Verdict, evaluate, issue};

/// `GET /sign-in/link`: open the confirm page and its cookie.
pub(crate) fn confirm_page() -> usize {
    let id = "0f0f0f0f-0f0f-4f0f-8f0f-0f0f0f0f0f0f";
    let query = format!("id={id}&token={}", "ab".repeat(32));
    let Ok(page) = sql::open_confirm(APP, "sign-in", "GET", &query, NOW) else {
        return 0;
    };
    page.statement().params().len() + page.set_cookie(NOW + 600).len()
}

/// `POST /sign-in/link` with the right link: keys, parse, reserve, compare, redeem.
pub(crate) fn confirm_post(setup: &(String, String, Vec<u8>)) -> usize {
    let keys = keys();
    let (cookie, body, digest) = setup;
    let Ok(confirmation) = LinkConfirmation::from_post("POST", Some(cookie), body) else {
        return 0;
    };
    let Ok(reserve) = sql::reserve_link(APP, "sign-in", &confirmation, NOW) else {
        return 0;
    };
    let identifier = body
        .split('&')
        .next()
        .unwrap_or_default()
        .trim_start_matches("id=");
    let row = ReservedRow {
        identifier: identifier.to_owned(),
        principal: ADDRESS.to_owned(),
        digest: digest.clone(),
        expires_at: NOW + 600,
        attempts: 1,
        attempt_limit: 5,
        reservation: marker(reserve.statement()),
    };
    let Ok(reservation) = reserve.reserved(row) else {
        return 0;
    };
    match evaluate(&keys, reservation, NOW + 1) {
        Verdict::Proven(proposal) => redeem(proposal),
        Verdict::Refused => 0,
    }
}

/// A real link confirmation: the cookie, the form body and the stored digest.
pub(crate) fn link_setup() -> (String, String, Vec<u8>) {
    let keys = keys();
    let new = issue(
        &keys,
        ChallengePolicy::default(),
        APP,
        ADDRESS,
        "sign-in",
        NOW,
    );
    let Ok(new) = new else {
        unreachable!("issue works")
    };
    let digest = new.record().link_digest().to_vec();
    let SendDecision::Send(delivery) = new.decide::<()>(Ok(&[1])) else {
        unreachable!("a send")
    };
    let id = delivery.record().identifier().to_owned();
    let token = delivery.secrets().link_token().to_owned();
    let query = format!("id={id}&token={token}");
    let Ok(page) = sql::open_confirm(APP, "sign-in", "GET", &query, NOW) else {
        unreachable!("the link is valid")
    };
    let cookie = page.set_cookie(NOW + 600);
    let cookie = cookie.split(';').next().unwrap_or_default().to_owned();
    let principal = ADDRESS.replace('@', "%40");
    let body = format!(
        "id={id}&token={token}&principal={principal}&nonce={}",
        page.nonce()
    );
    (cookie, body, digest)
}
