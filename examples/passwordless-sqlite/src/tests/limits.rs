//! The send limits on real SQLite: per address, per client, fail closed.

use super::*;
use passwordless_auth::SendRefusal;

/// What one issue request gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sent {
    /// An email with the code and the link.
    Code,
    /// An email with the link only (the code cap is reached).
    LinkOnly,
    /// No email.
    Refused(SendRefusal),
}

impl Sent {
    pub(super) fn of(result: &Result<Issued, SendRefusal>) -> Self {
        match result {
            Ok(issued) if issued.secrets.code().is_some() => Self::Code,
            Ok(_) => Self::LinkOnly,
            Err(refusal) => Self::Refused(*refusal),
        }
    }
}

/// The issue batch for `address` from `client` at `at`.
async fn record_send(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    limits: SendLimits,
    app: &str,
    address: &str,
    client: &str,
    at: i64,
) -> Sent {
    let request = IssueRequest {
        app,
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
    Sent::of(&issue_challenge(pool, keys, &request).await)
}

#[tokio::test]
async fn address_client_client_code_and_mail_limits_are_separate_and_counted_per_window() {
    let fixture = Fixture::new("send-limits").await;
    let limits = SendLimits::new(2, 3, 3, 5, 2, 5).unwrap();
    let now = 1_000_000;
    let send = |address: &'static str, client: &'static str, at: i64| {
        let pool = fixture.first.clone();
        async move { record_send(&pool, &keys(), limits, "app-a", address, client, at).await }
    };
    let reached = Sent::Refused(SendRefusal::LimitReached);
    assert_eq!(send("a@example.com", "client-1", now).await, Sent::Code);
    assert_eq!(send("a@example.com", "client-1", now).await, Sent::Code);
    // The address-and-client hourly limit.
    assert_eq!(send("a@example.com", "client-1", now).await, reached);
    // Another address from the same client works, up to the client limit.
    assert_eq!(send("b@example.com", "client-1", now).await, Sent::Code);
    assert_eq!(send("c@example.com", "client-1", now).await, reached);
    // The address has had its 2 code mails: other clients get the link only.
    assert_eq!(send("a@example.com", "client-2", now).await, Sent::LinkOnly);
    assert_eq!(send("a@example.com", "client-3", now).await, Sent::LinkOnly);
    // After one hour the hourly window is free again; the daily ones are not.
    let later = now + 3_601;
    assert_eq!(
        send("a@example.com", "client-1", later).await,
        Sent::LinkOnly
    );
    // 5 mails to the address in the day: the mail cap refuses everyone.
    assert_eq!(send("a@example.com", "client-1", later).await, reached);
    assert_eq!(send("a@example.com", "client-4", later).await, reached);
}

#[tokio::test]
async fn parallel_sends_cannot_pass_the_limit_together() {
    let fixture = Fixture::new("send-race").await;
    let key = keys();
    let now = 1_000_000;
    // One client, one send left; then two clients, room for one of them.
    for (limits, second_client) in [
        (SendLimits::new(1, 1, 10, 10, 3, 3).unwrap(), "client-1"),
        (SendLimits::new(5, 5, 10, 10, 1, 1).unwrap(), "client-2"),
    ] {
        let address = if second_client == "client-1" {
            "a@example.com"
        } else {
            "b@example.com"
        };
        let first = record_send(
            &fixture.first,
            &key,
            limits,
            "app-a",
            address,
            "client-1",
            now,
        );
        let second = record_send(
            &fixture.second,
            &key,
            limits,
            "app-a",
            address,
            second_client,
            now,
        );
        let (first, second) = tokio::join!(first, second);
        let refused = |sent: Sent| matches!(sent, Sent::Refused(_));
        assert_eq!(
            usize::from(!refused(first)) + usize::from(!refused(second)),
            1
        );
    }
}

#[tokio::test]
async fn a_limiter_error_refuses_the_send() {
    let fixture = Fixture::new("send-fail-closed").await;
    sqlx::query("DROP TABLE passwordless_sends")
        .execute(&fixture.first)
        .await
        .unwrap();
    let decision = record_send(
        &fixture.first,
        &keys(),
        SendLimits::default(),
        "app-a",
        "a@example.com",
        "client-1",
        1_000_000,
    )
    .await;
    assert_eq!(decision, Sent::Refused(SendRefusal::LimiterUnavailable));
}

#[tokio::test]
async fn the_send_log_holds_no_address_or_client() {
    let fixture = Fixture::new("send-digests").await;
    record_send(
        &fixture.first,
        &keys(),
        SendLimits::default(),
        "app-a",
        "a@example.com",
        "client-1",
        1_000_000,
    )
    .await;
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM passwordless_sends
         WHERE instr(address_digest, CAST('a@example.com' AS BLOB)) > 0
            OR instr(client_digest, CAST('client-1' AS BLOB)) > 0",
    )
    .fetch_one(&fixture.first)
    .await
    .unwrap();
    assert_eq!(found, 0);
}

#[tokio::test]
async fn a_refused_send_issues_no_challenge() {
    let fixture = Fixture::new("send-issue").await;
    let limits = SendLimits::new(1, 1, 10, 10, 3, 3).unwrap();
    let now = 1_000_000;
    let key = keys();
    let send = || {
        record_send(
            &fixture.first,
            &key,
            limits,
            "app-a",
            "a@example.com",
            "c",
            now,
        )
    };
    assert_eq!(send().await, Sent::Code);
    assert_eq!(send().await, Sent::Refused(SendRefusal::LimitReached));
    let challenges: i64 = sqlx::query_scalar("SELECT count(*) FROM passwordless_challenges")
        .fetch_one(&fixture.first)
        .await
        .unwrap();
    assert_eq!(challenges, 1, "the refused request wrote no challenge");
}

/// L2: one client that uses all of its sends for an address does not lock
/// the address out for the owner's own client. Since review 08 (A2) the
/// attacker's 10 mails also use up the address's code mails of the day (3
/// since review 10, M1), so the owner's client gets a link-only email (see
/// `lockout.rs`).
#[tokio::test]
async fn l2_one_client_cannot_lock_an_address_out_for_another_client() {
    let fixture = Fixture::new("send-lockout").await;
    let limits = SendLimits::default();
    let key = keys();
    let start = 1_000_000;
    let send = |client: &'static str, at: i64| {
        record_send(
            &fixture.first,
            &key,
            limits,
            "app-a",
            "victim@example.com",
            client,
            at,
        )
    };
    let mut sent = 0;
    for hour in 0..5 {
        for _ in 0..3 {
            if send("attacker", start + hour * 3_601).await
                != Sent::Refused(SendRefusal::LimitReached)
            {
                sent += 1;
            }
        }
    }
    assert_eq!(sent, 10, "the attacker's client is limited to 10 a day");
    let later = start + 5 * 3_601;
    assert_eq!(
        send("attacker", later).await,
        Sent::Refused(SendRefusal::LimitReached)
    );
    assert_eq!(send("owner", later).await, Sent::LinkOnly);
}
