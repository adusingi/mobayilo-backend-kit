//! The daily limit of one network on real SQLite: all clients of one
//! network share it, other networks do not, it slides with the day, and two
//! requests at the same time cannot pass it together.

use super::limits::Sent;
use super::*;
use passwordless_auth::SendRefusal;

/// One request for `address` from `client` of `network` at `at`.
pub(super) async fn from_network(
    pool: &SqlitePool,
    limits: SendLimits,
    address: &str,
    (client, network): (&str, &str),
    at: i64,
) -> Sent {
    let request = IssueRequest {
        app: "app-a",
        principal: address,
        purpose: "sign-in",
        policy: ChallengePolicy::default(),
        limits,
        address,
        client,
        network,
        previous_pending_token: None,
        now: at,
    };
    Sent::of(&issue_challenge(pool, &keys(), &request).await)
}

#[tokio::test]
async fn all_clients_of_one_network_share_its_daily_limit() {
    let fixture = Fixture::new("network-limit").await;
    let limits = SendLimits::default().with_network_per_day(4).unwrap();
    let now = 1_000_000;
    let pool = &fixture.first;
    let reached = Sent::Refused(SendRefusal::LimitReached);
    for index in 0..4 {
        let (address, client) = (format!("u{index}@example.com"), format!("c-{index}"));
        let sent = from_network(pool, limits, &address, (&client, "net-1"), now).await;
        assert_eq!(sent, Sent::Code, "{index}");
    }
    // A fifth client of the network, and a new address: the same refusal.
    let fifth = ("c-5", "net-1");
    assert_eq!(
        from_network(pool, limits, "new@example.com", fifth, now).await,
        reached
    );
    // Another network is not touched.
    let other = ("c-6", "net-2");
    assert_eq!(
        from_network(pool, limits, "new@example.com", other, now).await,
        Sent::Code
    );
    // The window slides: one second before the day ends it still refuses.
    let late = now + 86_399;
    assert_eq!(
        from_network(pool, limits, "x@example.com", fifth, late).await,
        reached
    );
    let next = now + 86_400;
    assert_eq!(
        from_network(pool, limits, "x@example.com", fifth, next).await,
        Sent::Code
    );
}

#[tokio::test]
async fn the_default_network_limit_refuses_the_201st_email_of_a_day() {
    let fixture = Fixture::new("network-default").await;
    let limits = SendLimits::default();
    let now = 1_000_000;
    let mut sent = 0;
    // 10 an hour per client (the client limit): 25 clients of one network.
    for index in 0..250 {
        let (address, client) = (format!("u{index}@example.com"), format!("c-{}", index / 10));
        let result = from_network(&fixture.first, limits, &address, (&client, "net"), now).await;
        sent += usize::from(!matches!(result, Sent::Refused(_)));
    }
    assert_eq!(sent, 200);
}

#[tokio::test]
async fn two_sends_of_one_network_at_the_same_time_cannot_pass_its_limit() {
    let fixture = Fixture::new("network-race").await;
    let limits = SendLimits::default().with_network_per_day(1).unwrap();
    for round in 0..25 {
        let network = format!("net-{round}");
        let (a, b) = (format!("a-{round}"), format!("b-{round}"));
        let (first, second) = tokio::join!(
            from_network(
                &fixture.first,
                limits,
                "a@example.com",
                (&a, &network),
                1_000_000
            ),
            from_network(
                &fixture.second,
                limits,
                "b@example.com",
                (&b, &network),
                1_000_000
            ),
        );
        let passed = [first, second]
            .iter()
            .filter(|sent| !matches!(sent, Sent::Refused(_)))
            .count();
        assert_eq!(passed, 1, "round {round}: {first:?} {second:?}");
    }
}

#[tokio::test]
async fn the_send_log_holds_no_network_text() {
    let fixture = Fixture::new("network-digest").await;
    let limits = SendLimits::default();
    let pair = ("client-1", "network:2001:db8:1::/48");
    from_network(&fixture.first, limits, "a@example.com", pair, 1_000_000).await;
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM passwordless_sends
         WHERE length(network_digest) = 32 AND instr(network_digest, CAST('2001:db8' AS BLOB)) = 0",
    )
    .fetch_one(&fixture.first)
    .await
    .unwrap();
    assert_eq!(found, 1, "one row, with a 32-byte digest and no text");
}
