//! M1 (review 10): codes are rationed per address and for the whole app,
//! a host can turn them off, and the stated bounds of a sliding day hold.

use super::limits::Sent;
use super::*;
use crate::{RedeemOutcome, redeem_and_rotate};
use passwordless_auth::{CodePolicy, SendRefusal, session_digest};

/// One issue request for `address` from `client` at `at`, with `limits`.
async fn send_at(
    pool: &SqlitePool,
    limits: SendLimits,
    address: &str,
    client: &str,
    at: i64,
) -> Result<Issued, SendRefusal> {
    let request = IssueRequest {
        app: "app-a",
        principal: address,
        purpose: "sign-in",
        policy: ChallengePolicy::default(),
        limits,
        address,
        client,
        network: client,
        previous_pending_token: None,
        now: at,
    };
    issue_challenge(pool, &keys(), &request).await
}

async fn sent(pool: &SqlitePool, limits: SendLimits, address: &str, client: &str, at: i64) -> Sent {
    Sent::of(&send_at(pool, limits, address, client, at).await)
}

#[tokio::test]
async fn m1_a_fourth_code_mail_to_an_address_in_a_day_is_link_only() {
    let fixture = Fixture::new("m1-ration").await;
    let now = now_unix_seconds();
    let mut got = Vec::new();
    for client in ["c-1", "c-2", "c-3", "c-4"] {
        let limits = SendLimits::default();
        got.push(sent(&fixture.first, limits, "victim@example.com", client, now).await);
    }
    assert_eq!(got, [Sent::Code, Sent::Code, Sent::Code, Sent::LinkOnly]);
}

#[tokio::test]
async fn m1_past_the_app_wide_cap_every_mail_is_link_only() {
    let fixture = Fixture::new("m1-app").await;
    let now = now_unix_seconds();
    // 1 000 code mails of other accounts in the last hour (the default cap).
    for index in 0..1_000 {
        sqlx::query(
            "INSERT INTO passwordless_sends (app, address_digest, client_digest, \
             principal_digest, sent_at, challenge_id, with_code) \
             VALUES ('app-a', ?1, ?1, ?1, ?2, ?3, 1)",
        )
        .bind(session_digest(&format!("a{index}")).to_vec())
        .bind(now - 3_599)
        .bind(format!("c{index}"))
        .execute(&fixture.first)
        .await
        .unwrap();
    }
    let limits = SendLimits::default();
    let fresh = send_at(&fixture.first, limits, "fresh@example.com", "fresh", now).await;
    let fresh = fresh.ok().unwrap();
    assert!(
        fresh.secrets.code().is_none(),
        "past the app cap: link only"
    );
    let guess = redeem_and_rotate(&fixture.first, &keys(), code(&fresh, "123456")).await;
    assert!(matches!(guess, RedeemOutcome::Refused));
    assert_eq!(attempts(&fixture.first, &fresh).await, 0);
    let page = confirm(&fixture.first, &fresh).await;
    let link = redeem_and_rotate(&fixture.first, &keys(), link(&fresh, &page)).await;
    assert!(
        matches!(link, RedeemOutcome::Authenticated(_)),
        "the link works"
    );
    // The window slides: once those mails are an hour old, codes return.
    let later = sent(&fixture.first, limits, "other@example.com", "x", now + 1).await;
    assert_eq!(later, Sent::Code);
    // The host setting.
    let one = limits.with_app_code_mails_per_hour(1).unwrap();
    assert_eq!(
        sent(&fixture.first, one, "third@example.com", "y", now + 2).await,
        Sent::LinkOnly
    );
}

#[tokio::test]
async fn m1_the_link_only_policy_never_sends_a_code() {
    let fixture = Fixture::new("m1-link-only").await;
    let limits = SendLimits::default().with_code_policy(CodePolicy::LinkOnly);
    let issued = send_at(
        &fixture.first,
        limits,
        "a@example.com",
        "c",
        now_unix_seconds(),
    )
    .await;
    let issued = issued.ok().unwrap();
    assert!(issued.secrets.code().is_none());
    let stored: (i64, i64) = sqlx::query_as(
        "SELECT attempt_limit, (SELECT with_code FROM passwordless_sends) \
         FROM passwordless_challenges",
    )
    .fetch_one(&fixture.first)
    .await
    .unwrap();
    assert_eq!(stored, (0, 0), "no code can ever be compared");
    let page = confirm(&fixture.first, &issued).await;
    let outcome = redeem_and_rotate(&fixture.first, &keys(), link(&issued, &page)).await;
    assert!(matches!(outcome, RedeemOutcome::Authenticated(_)));
}

/// The bounds of the README, for a sliding 24-hour window [w, w + 86 400)
/// and a 600-second challenge: the attempts in it come from challenges
/// issued in (w − 600, w + 86 400). Per address that is at most 2 · R code
/// mails; for the app at most 25 · C.
#[tokio::test]
async fn m1_the_bounds_of_a_sliding_day_hold_as_the_readme_states() {
    let fixture = Fixture::new("m1-bounds").await;
    let pool = &fixture.first;
    let w = 2_000_000;
    // Per address, R = 3: three code mails just before the window opens
    // and three more a day later, all inside one window of attempts.
    let limits = SendLimits::default();
    let mut codes = 0;
    for (index, at) in [w - 599, w - 599, w - 599, w - 599, w + 85_801, w + 85_801]
        .into_iter()
        .chain([w + 85_801, w + 85_801])
        .enumerate()
    {
        let client = format!("client-{index}");
        codes += usize::from(sent(pool, limits, "v@example.com", &client, at).await == Sent::Code);
    }
    assert_eq!(codes, 2 * 3, "2 · R code mails per address in one window");
    // For the app, C = 2: groups of C one hour apart, 25 groups in the span
    // (a new database, so the mails above do not count).
    let fixture = Fixture::new("m1-bounds-app").await;
    let pool = &fixture.first;
    let app = SendLimits::default()
        .with_app_code_mails_per_hour(2)
        .unwrap();
    let mut app_codes = 0;
    for group in 0..26 {
        let at = w - 599 + group * 3_600;
        for slot in 0..3 {
            let address = format!("u{group}-{slot}@example.com");
            let got = sent(pool, app, &address, &address, at).await;
            app_codes += usize::from(got == Sent::Code && at < w + 86_400);
        }
    }
    assert_eq!(app_codes, 25 * 2, "25 · C code mails for the app");
    // The worked examples of the README: A = 5, R = 3, C = 1 000.
    let worst = |accounts: u64| 5 * (25 * 1_000).min(2 * 3 * accounts);
    let average = |accounts: u64| 5 * (24 * 1_000).min(3 * accounts);
    assert_eq!((average(1_000), worst(1_000)), (15_000, 30_000));
    assert_eq!((average(1_000_000), worst(1_000_000)), (120_000, 125_000));
}

/// Kills the removal of the address ration, and its window cut to one hour,
/// in `RECORD_SEND` (review 12, N4): one address asked for with several
/// principals, from several clients, over more than an hour, still gets at
/// most R = 3 codes in a day.
#[tokio::test]
async fn n4_one_address_with_several_principals_gets_at_most_three_codes_a_day() {
    let fixture = Fixture::new("n4-address-ration").await;
    let now = now_unix_seconds();
    let mut got = Vec::new();
    for (index, hours_ago) in [4_i64, 3, 2, 0].into_iter().enumerate() {
        let principal = format!("principal-{index}");
        let client = format!("client-{index}");
        let request = IssueRequest {
            app: "app-a",
            principal: &principal,
            purpose: "sign-in",
            policy: ChallengePolicy::default(),
            limits: SendLimits::default(),
            address: "shared@example.com",
            client: &client,
            network: &client,
            previous_pending_token: None,
            now: now - hours_ago * 3_600,
        };
        got.push(Sent::of(
            &issue_challenge(&fixture.first, &keys(), &request).await,
        ));
    }
    assert_eq!(got, [Sent::Code, Sent::Code, Sent::Code, Sent::LinkOnly]);
}
