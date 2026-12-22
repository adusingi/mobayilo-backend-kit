//! A replay writes nothing and runs no count; each combination of a known
//! stamp and a reached limit; the limits of one form leave another form
//! alone; the prune keeps every stamp that a policy can accept.

use super::*;
use forms::sql::Value;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// The rows that the connection of `pool` has written since it opened.
async fn written(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT total_changes()")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn each_combination_of_a_known_stamp_and_a_reached_limit() {
    let fixture = Fixture::new("combinations").await;
    let pool = &fixture.first;
    let one = DailyLimits::new(1, 30, 200).unwrap();
    let first = accepted(NOW);
    // New stamp, limit not reached: one row.
    let before = written(pool).await;
    assert_eq!(send(pool, &first, 1, 1, one, NOW).await, SendDecision::Send);
    assert_eq!(written(pool).await - before, 1);
    // Known stamp, limit reached (client 1 has its one send): nothing.
    let before = written(pool).await;
    for at in [NOW, NOW + 5, NOW + 3_600] {
        let decision = send(pool, &first, 1, 1, one, at).await;
        assert_eq!(decision, SendDecision::AlreadySent);
    }
    assert_eq!(written(pool).await - before, 0, "a replay writes 0 rows");
    // Known stamp, limit not reached (another client, larger limits).
    let before = written(pool).await;
    let decision = send(pool, &first, 7, 7, DailyLimits::DEFAULT, NOW).await;
    assert_eq!(decision, SendDecision::AlreadySent);
    assert_eq!(written(pool).await - before, 0, "a replay writes 0 rows");
    // New stamp, limit reached: nothing.
    let before = written(pool).await;
    let decision = send(pool, &accepted(NOW), 1, 1, one, NOW).await;
    assert_eq!(decision, SendDecision::LimitReached);
    assert_eq!(written(pool).await - before, 0, "a refusal writes 0 rows");
    assert_eq!(rows(pool).await, 1);
}

const FEEDBACK: Form = Form::new("feedback", &[Field::text("message", "Message").required()]);

#[tokio::test]
async fn a_client_at_its_limit_on_one_form_can_send_on_another() {
    let fixture = Fixture::new("two-forms").await;
    let pool = &fixture.first;
    let one = DailyLimits::new(1, 1, 1).unwrap();
    assert_eq!(
        send(pool, &accepted(NOW), 1, 1, one, NOW).await,
        SendDecision::Send
    );
    assert_eq!(
        send(pool, &accepted(NOW), 1, 1, one, NOW).await,
        SendDecision::LimitReached
    );
    let stamp = KEYS.stamp(&FEEDBACK, NOW - 10).unwrap();
    let body = format!("{}&message=Hello", form_body(stamp.as_str()));
    let other = FEEDBACK
        .receive(&KEYS, body.as_bytes(), NOW, StampPolicy::DEFAULT)
        .unwrap()
        .unwrap();
    // The same client and network text: the digests are bound to the form.
    assert_eq!(send(pool, &other, 1, 1, one, NOW).await, SendDecision::Send);
}

#[tokio::test]
async fn the_prune_keeps_a_stamp_that_a_seven_day_policy_accepts() {
    let fixture = Fixture::new("prune-week").await;
    let pool = &fixture.first;
    let first = accepted(NOW);
    assert_eq!(
        send(pool, &first, 1, 1, LIMITS, NOW).await,
        SendDecision::Send
    );
    // The daily prune runs one day and 11 seconds later.
    let later = NOW + 86_411;
    crate::prune(pool, &sql::prune(later).unwrap())
        .await
        .unwrap();
    // A host with a policy of 7 days still accepts this stamp: the row
    // must still stop the replay.
    let week = StampPolicy::new(3, 7 * 86_400).unwrap();
    assert_eq!(week.max_age_seconds(), forms::MAX_AGE_LIMIT_SECONDS);
    let decision = send(pool, &first, 1, 1, LIMITS, later).await;
    assert_eq!(decision, SendDecision::AlreadySent);
    // After 7 days the row goes; the stamp is too old for every policy.
    let gone = NOW + 7 * 86_400 + 1;
    assert_eq!(crate::prune(pool, &sql::prune(gone).unwrap()).await, Ok(1));
}

const LIMITS: DailyLimits = DailyLimits::DEFAULT;

/// The SQLite VM steps of one record of `sent` from client 1 in network 1.
async fn steps(pool: &SqlitePool, sent: &Accepted, limits: DailyLimits) -> (SendDecision, u64) {
    let counted = Arc::new(AtomicU64::new(0));
    let mut connection = pool.acquire().await.unwrap();
    let inner = Arc::clone(&counted);
    connection
        .lock_handle()
        .await
        .unwrap()
        .set_progress_handler(1, move || {
            inner.fetch_add(1, Ordering::Relaxed);
            true
        });
    drop(connection);
    let decision = send(pool, sent, 1, 1, limits, NOW).await;
    let mut connection = pool.acquire().await.unwrap();
    connection
        .lock_handle()
        .await
        .unwrap()
        .remove_progress_handler();
    (decision, counted.load(Ordering::Relaxed))
}

#[tokio::test]
async fn a_known_stamp_runs_no_count() {
    let fixture = Fixture::new("no-count").await;
    let pool = &fixture.first;
    let first = accepted(NOW);
    assert_eq!(
        send(pool, &first, 1, 1, LIMITS, NOW).await,
        SendDecision::Send
    );
    // 20 000 rows of the same client, network and form in the window: each
    // count reads them.
    let made = sql::record(&KEYS, &first, "client:1", "network:1", LIMITS, NOW).unwrap();
    let digest = |n: usize| match made.statements()[0].params()[n] {
        Value::Blob(bytes) => bytes.to_vec(),
        _ => panic!("not a digest"),
    };
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20000) \
         INSERT INTO form_sends (form, stamp_digest, client_digest, network_digest, sent_at) \
         SELECT 'contact', randomblob(32), ?1, ?2, ?3 FROM n",
    )
    .bind(digest(2))
    .bind(digest(3))
    .bind(NOW - 10)
    .execute(pool)
    .await
    .unwrap();
    let high = DailyLimits::new(1_000_000, 1_000_000, 1_000_000).unwrap();
    let (counted, all) = steps(pool, &accepted(NOW), high).await;
    assert_eq!(counted, SendDecision::Send);
    let (replayed, few) = steps(pool, &first, high).await;
    assert_eq!(replayed, SendDecision::AlreadySent);
    assert!(all > 60_000, "three counts read 20 000 rows each: {all}");
    assert!(few < 500, "a known stamp reads no count: {few} steps");
}
