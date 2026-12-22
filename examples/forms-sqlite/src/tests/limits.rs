//! The daily limits, the window, a replay at a limit, the prune, the
//! checks of the table, and a storage that fails.

use super::*;

const LIMITS: DailyLimits = DailyLimits::DEFAULT;

#[tokio::test]
async fn ten_a_day_for_one_client_thirty_for_one_network_two_hundred_for_the_form() {
    let fixture = Fixture::new("limits").await;
    let pool = &fixture.first;
    for _ in 0..10 {
        assert_eq!(
            send(pool, &accepted(NOW), 1, 1, LIMITS, NOW).await,
            SendDecision::Send
        );
    }
    let decision = send(pool, &accepted(NOW), 1, 1, LIMITS, NOW).await;
    assert_eq!(decision, SendDecision::LimitReached, "11th of one client");
    for client in 2..=21 {
        assert_eq!(
            send(pool, &accepted(NOW), client, 1, LIMITS, NOW).await,
            SendDecision::Send
        );
    }
    let decision = send(pool, &accepted(NOW), 99, 1, LIMITS, NOW).await;
    assert_eq!(decision, SendDecision::LimitReached, "31st of one network");
    for n in 100..270 {
        assert_eq!(
            send(pool, &accepted(NOW), n, n, LIMITS, NOW).await,
            SendDecision::Send
        );
    }
    let decision = send(pool, &accepted(NOW), 999, 999, LIMITS, NOW).await;
    assert_eq!(decision, SendDecision::LimitReached, "201st of the form");
    assert_eq!(rows(pool).await, 200);
}

#[tokio::test]
async fn the_window_is_the_last_24_hours() {
    let fixture = Fixture::new("window").await;
    let pool = &fixture.first;
    let start = NOW - 86_400 + 1;
    for _ in 0..10 {
        assert_eq!(
            send(pool, &accepted(start), 1, 1, LIMITS, start).await,
            SendDecision::Send
        );
    }
    let still = send(pool, &accepted(NOW), 1, 1, LIMITS, NOW).await;
    assert_eq!(
        still,
        SendDecision::LimitReached,
        "86 399 s ago still counts"
    );
    let later = send(pool, &accepted(NOW + 1), 1, 1, LIMITS, NOW + 1).await;
    assert_eq!(later, SendDecision::Send, "86 400 s ago no longer counts");
}

#[tokio::test]
async fn a_replay_at_a_limit_is_already_sent_not_the_limit() {
    let fixture = Fixture::new("replay-limit").await;
    let pool = &fixture.first;
    let limits = DailyLimits::new(1, 30, 200).unwrap();
    let first = accepted(NOW);
    assert_eq!(
        send(pool, &first, 1, 1, limits, NOW).await,
        SendDecision::Send
    );
    assert_eq!(
        send(pool, &first, 1, 1, limits, NOW + 5).await,
        SendDecision::AlreadySent
    );
    assert_eq!(
        send(pool, &accepted(NOW), 1, 1, limits, NOW).await,
        SendDecision::LimitReached
    );
    assert_eq!(rows(pool).await, 1);
}

#[tokio::test]
async fn the_prune_deletes_only_rows_older_than_seven_days() {
    let fixture = Fixture::new("prune").await;
    let pool = &fixture.first;
    let week = 7 * 86_400;
    for (n, at) in [NOW - week - 1, NOW - week, NOW - week + 1]
        .into_iter()
        .enumerate()
    {
        let decision = send(pool, &accepted(at), n as u32, 1, LIMITS, at).await;
        assert_eq!(decision, SendDecision::Send);
    }
    let statement = sql::prune(NOW).unwrap();
    assert_eq!(crate::prune(pool, &statement).await, Ok(1));
    let times: Vec<i64> = sqlx::query_scalar("SELECT sent_at FROM form_sends ORDER BY sent_at")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(times, [NOW - week, NOW - week + 1]);
}

#[tokio::test]
async fn the_table_takes_only_digests_the_form_name_and_seconds() {
    let fixture = Fixture::new("checks").await;
    let pool = &fixture.first;
    let digest = vec![1_u8; 32];
    let insert = "INSERT INTO form_sends (form, stamp_digest, client_digest, network_digest, sent_at) \
                  VALUES (?1, ?2, ?3, ?4, ?5)";
    let bad: [(&str, Vec<u8>, &str); 5] = [
        ("contact", vec![1; 31], "short digest"),
        ("", digest.clone(), "empty form"),
        (&"f".repeat(65), digest.clone(), "long form"),
        ("contact", digest.clone(), "text time"),
        ("contact", digest.clone(), "negative time"),
    ];
    for (n, (form, stamp, why)) in bad.into_iter().enumerate() {
        let query = sqlx::query(insert)
            .bind(form)
            .bind(stamp)
            .bind(vec![2_u8; 32])
            .bind(vec![3_u8; 32]);
        let query = match n {
            3 => query.bind("now"),
            4 => query.bind(-1_i64),
            _ => query.bind(NOW),
        };
        assert!(query.execute(pool).await.is_err(), "{why}");
    }
}

#[tokio::test]
async fn a_storage_failure_sends_nothing() {
    let fixture = Fixture::new("failure").await;
    let pool = &fixture.first;
    sqlx::query("DROP TABLE form_sends")
        .execute(pool)
        .await
        .unwrap();
    let decision = send(pool, &accepted(NOW), 1, 1, LIMITS, NOW).await;
    assert_eq!(
        decision,
        SendDecision::Unavailable,
        "a migration that did not run"
    );
    pool.close().await;
    let decision = send(pool, &accepted(NOW), 1, 1, LIMITS, NOW).await;
    assert_eq!(decision, SendDecision::Unavailable, "a closed database");
}
