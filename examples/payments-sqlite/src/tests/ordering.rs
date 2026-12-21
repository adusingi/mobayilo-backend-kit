//! R-M2: subscription states are ordered by facts, never by the host clock.
//!
//! Stripe's subscription changes over time, each change sends an event, and
//! each delivery runs the reference handler: read the host's rows, fetch
//! the subscription, run one batch. The fetch is NOT fixed in advance: it
//! reads Stripe's state at the moment it runs, and its answer can arrive
//! late, after other deliveries committed. Every step of every delivery and
//! every change of Stripe's state interleave in all orders, and the host
//! clocks of the deliveries disagree.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event, refresh_subscription};
use std::sync::{Arc, Mutex};
use stripe_protocol::Answer;
use subscription_payments::sql::{insert_customer, select_user_subscriptions};
use subscription_payments::{Access, PastDuePolicy, Status, StoredSubscription, access};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

const DAHLIA: &str = "2026-08-26.dahlia";
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};
const MONTH: i64 = 2_592_000;

/// Stripe's subscription at one moment: its status and its billing period
/// (0 is the first month, 1 the next one).
#[derive(Clone, Copy, Debug)]
struct State(&'static str, i64);

fn object(state: State) -> Value {
    let start = NOW - 100 + state.1 * MONTH;
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": NOW - 100, "status": state.0,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": start, "current_period_end": start + MONTH}]}})
}

/// One step of a schedule.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Stripe moves to the next state of the timeline.
    Change,
    /// Delivery `d` starts: it verifies and reads the host's rows.
    Start(usize),
    /// Stripe answers the fetch of delivery `d` with its state now.
    Fetch(usize),
    /// The answer reaches delivery `d`, which runs its batch.
    Finish(usize),
}

/// The steps that may run next: the next change, and the next step of
/// each delivery; delivery `d` starts only after the change that sent its
/// event (`sent[d]` changes done).
fn enabled(changes: usize, sent: &[usize], done: usize, at: &[u8]) -> Vec<Step> {
    let mut steps = Vec::new();
    if done < changes {
        steps.push(Step::Change);
    }
    for (delivery, step) in at.iter().enumerate() {
        steps.push(match step {
            0 if done >= sent[delivery] => Step::Start(delivery),
            1 => Step::Fetch(delivery),
            2 => Step::Finish(delivery),
            _ => continue,
        });
    }
    steps
}

/// Applies a step to the progress counters.
fn advance(step: Step, done: &mut usize, at: &mut [u8]) {
    match step {
        Step::Change => *done += 1,
        Step::Start(d) | Step::Fetch(d) | Step::Finish(d) => at[d] += 1,
    }
}

/// Every schedule.
fn schedules(changes: usize, sent: &[usize]) -> Vec<Vec<Step>> {
    let mut out = Vec::new();
    let mut stack = vec![(0, vec![0_u8; sent.len()], Vec::new())];
    while let Some((done, at, path)) = stack.pop() {
        let next = enabled(changes, sent, done, &at);
        if next.is_empty() {
            out.push(path);
            continue;
        }
        for step in next {
            let (mut done, mut at, mut path) = (done, at.clone(), path.clone());
            advance(step, &mut done, &mut at);
            path.push(step);
            stack.push((done, at, path));
        }
    }
    out
}

/// `count` random schedules (a fixed seed, so every run is the same), for
/// scenarios with too many schedules to run them all.
fn sampled(changes: usize, sent: &[usize], count: usize) -> Vec<Vec<Step>> {
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut out = Vec::new();
    for _ in 0..count {
        let (mut done, mut at, mut path) = (0, vec![0_u8; sent.len()], Vec::new());
        loop {
            let next = enabled(changes, sent, done, &at);
            if next.is_empty() {
                break;
            }
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let step = next[usize::try_from(seed % next.len() as u64).unwrap()];
            advance(step, &mut done, &mut at);
            path.push(step);
        }
        out.push(path);
    }
    out
}

struct Running {
    fetch: Option<oneshot::Sender<()>>,
    fetched: Option<oneshot::Receiver<()>>,
    finish: Option<oneshot::Sender<()>>,
    handle: Option<JoinHandle<Answer>>,
}

async fn start(
    pool: &SqlitePool,
    stripe: &Arc<Mutex<State>>,
    kind: &'static str,
    at: i64,
) -> Running {
    let (reached, at_fetch) = oneshot::channel();
    let (fetch, go_fetch) = oneshot::channel::<()>();
    let (fetched_tx, fetched) = oneshot::channel();
    let (finish, go_finish) = oneshot::channel::<()>();
    let pool = pool.clone();
    let stripe = Arc::clone(stripe);
    let snapshot = *stripe.lock().unwrap();
    let handle = tokio::spawn(async move {
        let raw = event("evt_sub", kind, DAHLIA, object(snapshot));
        let header = sign(&raw);
        let fetch = async move |_: &stripe_protocol::Request| {
            reached.send(()).unwrap();
            go_fetch.await.unwrap();
            let body = object(*stripe.lock().unwrap()).to_string().into_bytes();
            fetched_tx.send(()).unwrap();
            go_finish.await.unwrap();
            Some(body)
        };
        handle_subscription_event(&pool, APP, &raw, &header, at, fetch)
            .await
            .answer
    });
    at_fetch.await.unwrap();
    Running {
        fetch: Some(fetch),
        fetched: Some(fetched),
        finish: Some(finish),
        handle: Some(handle),
    }
}

async fn stored(pool: &SqlitePool) -> Vec<StoredSubscription> {
    run(pool, &select_user_subscriptions("user_42"))
        .await
        .unwrap()
        .iter()
        .map(|row| StoredSubscription {
            subscription_id: row.get("subscription_id"),
            customer_id: row.get("customer_id"),
            price_id: row.get("price_id"),
            status: Status::parse(row.get("status")).unwrap(),
            current_period_end: row.get("current_period_end"),
            trial_used: row.get::<i64, _>("trial_used") == 1,
            unsettled: row.get::<i64, _>("unsettled") == 1,
            past_due_since: row.get("past_due_since"),
        })
        .collect()
}

/// A fresh in-memory database with the subscription schema only.
async fn subscription_db() -> SqlitePool {
    let options = SqliteConnectOptions::from_str("sqlite::memory:").unwrap();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    initialize(&pool, subscription_payments::sql::SCHEMA)
        .await
        .unwrap();
    pool
}

/// Runs one schedule on an emptied database.
async fn execute(
    pool: &SqlitePool,
    timeline: &[State],
    deliveries: &[(&'static str, usize)],
    schedule: &[Step],
) {
    sqlx::raw_sql("DELETE FROM subscriptions; DELETE FROM subscription_customers;")
        .execute(pool)
        .await
        .unwrap();
    run(pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    let stripe = Arc::new(Mutex::new(timeline[0]));
    let mut changes = 0;
    let mut running: Vec<Option<Running>> = deliveries.iter().map(|_| None).collect();
    for (clock, step) in schedule.iter().enumerate() {
        match *step {
            Step::Change => {
                changes += 1;
                *stripe.lock().unwrap() = timeline[changes];
            }
            Step::Start(d) => {
                // Clock skew between machines: each later delivery has an
                // EARLIER host clock. Ordering must not depend on it.
                let at = NOW + 20 - i64::try_from(clock).unwrap();
                running[d] = Some(start(pool, &stripe, deliveries[d].0, at).await);
            }
            Step::Fetch(d) => {
                let delivery = running[d].as_mut().unwrap();
                delivery.fetch.take().unwrap().send(()).unwrap();
                delivery.fetched.take().unwrap().await.unwrap();
            }
            Step::Finish(d) => {
                let delivery = running[d].as_mut().unwrap();
                delivery.finish.take().unwrap().send(()).unwrap();
                let answer = delivery.handle.take().unwrap().await.unwrap();
                assert_eq!(answer, Answer::Accept, "{schedule:?}");
            }
        }
    }
}

/// Checks every schedule. When all deliveries are done, a settled row is
/// Stripe's final state; an unsettled row makes `access` ask for a
/// refresh (never `Denied` for a payer, never `Granted` for a non-payer);
/// and one refresh settles it on the final state.
/// `sample` runs that many random schedules instead of all of them.
/// Returns the number of schedules run and how many ended unsettled.
async fn check(
    timeline: &[State],
    deliveries: &[(&'static str, usize)],
    sample: Option<usize>,
) -> (usize, usize) {
    let sent: Vec<usize> = deliveries.iter().map(|delivery| delivery.1).collect();
    let changes = timeline.len() - 1;
    let all = match sample {
        Some(count) => sampled(changes, &sent, count),
        None => schedules(changes, &sent),
    };
    let last = timeline[timeline.len() - 1];
    let pays = Status::parse(last.0).unwrap().grants_access();
    let expected = if pays {
        Access::Granted
    } else {
        Access::Denied
    };
    let mut unsettled = 0;
    let pool = subscription_db().await;
    for schedule in &all {
        execute(&pool, timeline, deliveries, schedule).await;
        let rows = stored(&pool).await;
        let result = access(&rows, NOW + 1_000, 0, PastDuePolicy::default());
        if rows[0].unsettled {
            unsettled += 1;
            assert_eq!(result, Access::RefreshFirst, "{rows:?} {schedule:?}");
        } else {
            assert_eq!(rows[0].status.as_str(), last.0, "{rows:?} {schedule:?}");
            assert_eq!(result, expected, "{rows:?} {schedule:?}");
        }
        let body = object(last).to_string().into_bytes();
        let refresh = refresh_subscription(&pool, APP, "cus_user", "sub_1", NOW, async |_: &_| {
            Some(body)
        });
        assert_eq!(refresh.await.answer, Answer::Accept);
        let rows = stored(&pool).await;
        assert!(!rows[0].unsettled, "a lone refresh settles: {schedule:?}");
        assert_eq!(rows[0].status.as_str(), last.0);
        assert_eq!(
            access(&rows, NOW + 1_000, 0, PastDuePolicy::default()),
            expected
        );
    }
    (all.len(), unsettled)
}

#[tokio::test]
async fn r_m2_a_stale_incomplete_never_denies_a_paying_customer() {
    // The normal Checkout sequence: created (incomplete), then updated
    // (active) after the first invoice is paid.
    let timeline = [State("incomplete", 0), State("active", 0)];
    let deliveries = [
        ("customer.subscription.created", 0),
        ("customer.subscription.updated", 1),
        // A Stripe retry of the first event, which can start late.
        ("customer.subscription.created", 0),
    ];
    let (schedules, unsettled) = check(&timeline, &deliveries, None).await;
    // Leaving `incomplete` is a fact: no schedule stays undecided.
    assert_eq!((schedules, unsettled), (4200, 0));
}

#[tokio::test]
async fn r_m2_a_newer_unpaid_never_loses_to_an_older_active() {
    let timeline = [State("active", 0), State("unpaid", 0)];
    let deliveries = [
        ("customer.subscription.updated", 0),
        ("customer.subscription.updated", 1),
        ("customer.subscription.updated", 0),
    ];
    let (schedules, unsettled) = check(&timeline, &deliveries, None).await;
    // Same period, two states: undecided schedules ask for a refresh.
    assert_eq!((schedules, unsettled), (4200, 658));
}

#[tokio::test]
async fn r_m2_a_payment_after_unpaid_restores_access_in_every_order() {
    let timeline = [State("unpaid", 0), State("active", 0)];
    let deliveries = [
        ("customer.subscription.updated", 0),
        ("customer.subscription.updated", 1),
        ("customer.subscription.updated", 0),
    ];
    let (schedules, unsettled) = check(&timeline, &deliveries, None).await;
    assert_eq!((schedules, unsettled), (4200, 658));
}

#[tokio::test]
async fn r_m2_renewals_failures_and_recovery_over_two_periods() {
    // A renewal fails (past_due in the next period), then the payment is
    // retried and succeeds. 1,500 random schedules of about 33 million.
    let timeline = [State("active", 0), State("past_due", 1), State("active", 1)];
    let deliveries = [
        ("customer.subscription.updated", 0),
        ("customer.subscription.updated", 1),
        ("customer.subscription.updated", 2),
        ("customer.subscription.updated", 1),
    ];
    let (schedules, unsettled) = check(&timeline, &deliveries, Some(1_500)).await;
    assert_eq!(schedules, 1_500);
    assert!(unsettled < schedules, "{unsettled}");
}
