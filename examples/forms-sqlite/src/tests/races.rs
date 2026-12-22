//! Requests at the same time: two sends of one stamp, and parallel sends
//! at a limit, on two connections and several threads.

use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_sends_of_one_stamp_at_the_same_time_send_once() {
    let fixture = Fixture::new("one-stamp").await;
    for round in 0..25_u32 {
        let sent = accepted(NOW);
        let limits = DailyLimits::DEFAULT;
        let (a, b) = tokio::join!(
            send(&fixture.first, &sent, round, round, limits, NOW),
            send(&fixture.second, &sent, round, round, limits, NOW),
        );
        let mut both = [a, b];
        both.sort_by_key(|decision| *decision as u8);
        let expected = [SendDecision::Send, SendDecision::AlreadySent];
        assert_eq!(both, expected, "round {round}");
    }
    assert_eq!(rows(&fixture.first).await, 25, "one row per stamp");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_sends_at_a_limit_never_pass_it() {
    let fixture = Fixture::new("limit").await;
    let limits = DailyLimits::new(3, 30, 200).unwrap();
    let mut tasks = Vec::new();
    for n in 0..12 {
        let pool = if n % 2 == 0 {
            fixture.first.clone()
        } else {
            fixture.second.clone()
        };
        let sent = accepted(NOW);
        tasks.push(tokio::spawn(async move {
            send(&pool, &sent, 1, 1, limits, NOW).await
        }));
    }
    let mut decisions = Vec::new();
    for task in tasks {
        decisions.push(task.await.unwrap());
    }
    let count = |d| decisions.iter().filter(|x| **x == d).count();
    assert_eq!(count(SendDecision::Send), 3, "{decisions:?}");
    assert_eq!(count(SendDecision::LimitReached), 9, "{decisions:?}");
    assert_eq!(
        rows(&fixture.first).await,
        3,
        "a refused send stores nothing"
    );
}
