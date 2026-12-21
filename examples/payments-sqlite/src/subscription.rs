//! The reference subscription webhook handler: what a Worker does with D1.
//! Three steps at most: read the customer row and the subscription's
//! revision (one statement), THEN fetch the fresh subscription from Stripe
//! (no database), then run one batch. The host clock orders nothing.

use crate::{StorageError, run, run_batch};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};
use stripe_protocol::sql::Value;
use stripe_protocol::{Answer, Ownership, Request};
use subscription_payments::sql::{SubscriptionBatch, select_customer};
use subscription_payments::{
    CustomerBinding, LifecycleIgnore, LifecycleOutcome, RefreshOutcome, SubscriptionEvent,
    decide_lifecycle, decide_refresh, parse_subscription_from_own_stripe_call,
    subscription_lookup_request, verify_subscription_event,
};

/// The answer to Stripe and what the delivery stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionWebhook {
    /// How the endpoint answers.
    pub answer: Answer,
    /// The decision, when the event was ours and verified.
    pub outcome: Option<LifecycleOutcome>,
    /// For a refresh: its decision, when Stripe's answer was read.
    pub refresh: Option<RefreshOutcome>,
    /// After a batch: the user's subscriptions that are not terminal.
    /// More than one is a duplicate (alert or refund).
    pub live: Vec<String>,
    /// After a batch: the row is unsettled (the order of two fetches was
    /// not decided), read in the batch itself. Unless `held`, call
    /// [`refresh_subscription`] now or before the next access check.
    pub unsettled: bool,
    /// After a batch: a refresh could not store Stripe's state; alert an
    /// operator. Access reads the stored state and asks for no refresh.
    pub held: bool,
}

fn answer(answer: Answer) -> SubscriptionWebhook {
    SubscriptionWebhook {
        answer,
        outcome: None,
        refresh: None,
        live: Vec::new(),
        unsettled: false,
        held: false,
    }
}

/// The value of a named column of a SQLite row, for
/// [`subscription_payments::sql::CustomerQuery::binding`].
fn column(row: &SqliteRow, name: &str) -> Option<Value> {
    if let Ok(number) = row.try_get::<i64, _>(name) {
        return Some(Value::Integer(number));
    }
    row.try_get::<String, _>(name).ok().map(Value::Text)
}

/// The customer row and the subscription's revision, read in one
/// statement BEFORE the fetch. `Ok(None)` when the customer has no row;
/// `Err` when the database failed.
async fn read_binding(
    pool: &SqlitePool,
    customer_id: &str,
    subscription_id: &str,
) -> Result<Option<CustomerBinding>, StorageError> {
    let query =
        select_customer(customer_id, subscription_id).map_err(|_| StorageError::Unavailable)?;
    let rows = run(pool, query.statement()).await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    query
        .binding(|name| column(row, name))
        .map(Some)
        .map_err(|_| StorageError::Unavailable)
}

/// Runs one batch (one atomic unit) and reads what it returns.
async fn store(pool: &SqlitePool, batch: &SubscriptionBatch) -> SubscriptionWebhook {
    let Ok(results) = run_batch(pool, batch.statements()).await else {
        return answer(Answer::Retry);
    };
    let flag = |name: &str| {
        results
            .get(1)
            .and_then(|rows| rows.first())
            .is_some_and(|row| row.try_get::<i64, _>(name).ok() == Some(1))
    };
    SubscriptionWebhook {
        unsettled: flag("unsettled"),
        held: flag("held"),
        live: results
            .last()
            .into_iter()
            .flatten()
            .filter_map(|row| row.try_get("subscription_id").ok())
            .collect(),
        ..answer(Answer::Accept)
    }
}

/// The application's subscription configuration.
#[derive(Clone, Copy, Debug)]
pub struct SubscriptionApp<'a> {
    /// The webhook signing secrets (current and previous).
    pub secrets: &'a [&'a [u8]],
    /// The ownership marker.
    pub ownership: Ownership<'a>,
    /// The prices the application sells.
    pub known_prices: &'a [&'a str],
}

/// Handles one webhook delivery. `fetch` is the host's authenticated
/// transport to Stripe: it sends the request and returns the HTTP status
/// and the body of every answer (also of an error answer), or `None` on a
/// transport failure.
pub async fn handle_subscription_event(
    pool: &SqlitePool,
    app: SubscriptionApp<'_>,
    raw: &[u8],
    signature_header: &str,
    now: i64,
    fetch: impl AsyncFnOnce(&Request) -> Option<(u16, Vec<u8>)>,
) -> SubscriptionWebhook {
    let ownership = app.ownership;
    let verified = verify_subscription_event(raw, signature_header, app.secrets, now, ownership);
    let event = match verified {
        Ok(SubscriptionEvent::Lifecycle(event)) => event,
        Ok(SubscriptionEvent::Ignored(_)) => return answer(Answer::Accept),
        Err(error) => return answer(error.answer()),
    };
    // Unit 1, BEFORE the fetch: the customer row and the row's revision.
    let binding = match read_binding(pool, event.customer_id(), event.subscription_id()).await {
        Ok(Some(binding)) => binding,
        Ok(None) => {
            return SubscriptionWebhook {
                outcome: Some(LifecycleOutcome::Ignore(LifecycleIgnore::UnknownCustomer)),
                ..answer(Answer::Accept)
            };
        }
        Err(StorageError::Unavailable) => return answer(Answer::Retry),
    };
    // The fresh state: Stripe's answer to the host's own request, made
    // from the binding.
    let pending = subscription_lookup_request(binding);
    let Some((status, body)) = fetch(pending.request()).await else {
        return answer(Answer::Retry);
    };
    let fresh = match parse_subscription_from_own_stripe_call(status, &body, &pending, ownership) {
        Ok(fresh) => fresh,
        Err(error) => return answer(error.answer()),
    };
    let outcome = match decide_lifecycle(&event, &fresh, app.known_prices, now) {
        Ok(outcome) => outcome,
        Err(error) => return answer(error.answer()),
    };
    let mut result = match &outcome {
        LifecycleOutcome::Apply(batch) => store(pool, batch).await,
        LifecycleOutcome::Ignore(_) | LifecycleOutcome::Review(_) => answer(Answer::Accept),
    };
    if result.answer == Answer::Accept {
        result.outcome = Some(outcome);
    }
    result
}

/// Refreshes one subscription without an event: when [`subscription_payments::access`]
/// answered `RefreshFirst`, or a batch left the row unsettled. Same three
/// steps as a delivery; `now` is for audit only. Every refresh that reads
/// Stripe's answer ends in a batch, so `unsettled` and `held` are the
/// row's truth after it. `Retry`: the refresh failed (the transport, or an
/// error answer of Stripe such as a 429, 5xx or 401) and wrote nothing;
/// show a temporary error and try again on a later request, not in a loop.
pub async fn refresh_subscription(
    pool: &SqlitePool,
    app: SubscriptionApp<'_>,
    customer_id: &str,
    subscription_id: &str,
    now: i64,
    fetch: impl AsyncFnOnce(&Request) -> Option<(u16, Vec<u8>)>,
) -> SubscriptionWebhook {
    let Ok(Some(binding)) = read_binding(pool, customer_id, subscription_id).await else {
        return answer(Answer::Retry);
    };
    let pending = subscription_lookup_request(binding);
    let Some((status, body)) = fetch(pending.request()).await else {
        return answer(Answer::Retry);
    };
    let known_prices = app.known_prices;
    let outcome = match decide_refresh(&pending, status, &body, app.ownership, known_prices, now) {
        Ok(outcome) => outcome,
        Err(_) => return answer(Answer::Retry),
    };
    let (RefreshOutcome::Apply(batch) | RefreshOutcome::Hold(_, batch)) = &outcome;
    let mut result = store(pool, batch).await;
    if result.answer == Answer::Accept {
        result.refresh = Some(outcome);
    }
    result
}
