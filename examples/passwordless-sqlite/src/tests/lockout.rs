//! A2 and N3 (review 08): asking for an address cannot lock its owner out
//! cheaply, and the code cap holds per principal across addresses.

use super::limits::Sent;
use super::*;
use crate::{RedeemOutcome, redeem_and_rotate};
use passwordless_auth::SendRefusal;

/// One request for `principal` at `address` from `client`, now.
async fn request(pool: &SqlitePool, principal: &str, address: &str, client: &str) -> Sent {
    Sent::of(&send(pool, principal, address, client).await)
}

async fn send(
    pool: &SqlitePool,
    principal: &str,
    address: &str,
    client: &str,
) -> Result<Issued, SendRefusal> {
    let request = IssueRequest {
        app: "app-a",
        principal,
        purpose: "sign-in",
        policy: ChallengePolicy::default(),
        limits: SendLimits::default(),
        address,
        client,
        network: client,
        previous_pending_token: None,
        now: now_unix_seconds(),
    };
    issue_challenge(pool, &keys(), &request).await
}

/// Before review 08, three clients that asked once each made a new client
/// of the owner get `LimitReached` for a day. Now the attackers' requests
/// use up only the 3 code mails of the address (10 before review 10, M1);
/// the owner's new client gets a link-only email that signs in. Only the
/// 50-mail cap refuses.
#[tokio::test]
async fn a2_past_the_code_cap_the_owner_gets_a_link_and_only_the_mail_cap_refuses() {
    let fixture = Fixture::new("a2").await;
    let pool = &fixture.first;
    let victim = "victim@example.com";
    let mut codes = 0;
    for client in ["attacker-1", "attacker-2", "attacker-3"] {
        assert_eq!(request(pool, victim, victim, client).await, Sent::Code);
        codes += 1;
    }
    for index in 0..7 {
        let client = format!("attacker-more-{index}");
        assert_eq!(request(pool, victim, victim, &client).await, Sent::LinkOnly);
    }
    assert_eq!(codes, 3);
    let owner = send(pool, victim, victim, "owner-new").await.ok().unwrap();
    assert!(
        owner.secrets.code().is_none(),
        "past the code cap: link only"
    );
    // No code can be compared for this challenge, even from its browser.
    let guess = redeem_and_rotate(pool, &keys(), code(&owner, "123456")).await;
    assert!(matches!(guess, RedeemOutcome::Refused));
    assert_eq!(attempts(pool, &owner).await, 0);
    let page = confirm(pool, &owner).await;
    let signed_in = redeem_and_rotate(pool, &keys(), link(&owner, &page)).await;
    assert!(matches!(signed_in, RedeemOutcome::Authenticated(_)));
    // Mail bombing: 50 emails to the address in a day, then refuse.
    let mut mails = 11;
    // Bounded, so that a missing cap fails the test instead of hanging it.
    for index in 0..60 {
        let client = format!("bomber-{index}");
        match request(pool, victim, victim, &client).await {
            Sent::LinkOnly => mails += 1,
            refused => {
                assert_eq!(refused, Sent::Refused(SendRefusal::LimitReached));
                break;
            }
        }
    }
    assert_eq!(mails, 50);
}

/// N3: the code cap counts per principal, so a principal with several
/// addresses (or a host whose account lookup is looser than the address
/// normalization) still gets at most 3 code mails a day.
#[tokio::test]
async fn n3_the_code_cap_holds_per_principal_across_addresses() {
    let fixture = Fixture::new("n3").await;
    let pool = &fixture.first;
    for index in 0..3 {
        let address = format!("user+{index}@example.com");
        let client = format!("client-{index}");
        assert_eq!(request(pool, "user-7", &address, &client).await, Sent::Code);
    }
    let fresh = request(pool, "user-7", "other@example.com", "client-x").await;
    assert_eq!(fresh, Sent::LinkOnly);
    let stranger = request(pool, "user-8", "other@example.com", "client-y").await;
    assert_eq!(stranger, Sent::Code, "another principal has its own cap");
}
