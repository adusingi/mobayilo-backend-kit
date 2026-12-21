//! The reference subscription webhook handler: what a Worker does with D1.
//! Three steps at most: read the customer row and the subscription's
//! revision (one statement), THEN fetch the fresh subscription from Stripe
//! (no database), then run one batch. The host clock orders nothing.

use crate::{StorageError, run, run_batch};
use sqlx::{Row, SqlitePool};
use stripe_protocol::{Answer, Ownership, Request};
use subscription_payments::sql::select_customer;
use subscription_payments::{
    CustomerBinding, LifecycleOutcome, SubscriptionEvent, decide_lifecycle, decide_refresh,
    parse_subscription_from_own_stripe_call, subscription_lookup_request,
    verify_subscription_event,
};

/// The answer to Stripe and what the delivery stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionWebhook {
    /// How the endpoint answers.
    pub answer: Answer,
    /// The decision, when the event was ours and verified.
    pub outcome: Option<LifecycleOutcome>,
    /// After an applied batch: the user's subscriptions that are not
    /// terminal. More than one is a duplicate (alert or refund).
    pub live: Vec<String>,
    /// True when the batch left the row unsettled (the order of two
    /// fetches was not decided): call [`refresh_subscription`] now or
    /// before the next access check.
    pub unsettled: bool,
}

fn answer(answer: Answer) -> SubscriptionWebhook {
    SubscriptionWebhook {
        answer,
        outcome: None,
        live: Vec::new(),
        unsettled: false,
    }
}

/// The customer row and the subscription's revision, read in one
/// statement BEFORE the fetch. `Err` when the database failed.
async fn read_binding(
    pool: &SqlitePool,
    customer_id: &str,
    subscription_id: &str,
) -> Result<Option<(String, bool, i64)>, StorageError> {
    let rows = run(pool, &select_customer(customer_id, subscription_id)).await?;
    Ok(rows.first().and_then(|row| {
        let user: String = row.try_get("user_id").ok()?;
        let livemode: i64 = row.try_get("livemode").ok()?;
        let revision: i64 = row.try_get("revision").ok()?;
        Some((user, livemode == 1, revision))
    }))
}

/// Runs the batch of an applied outcome and reads what it returns.
async fn store(pool: &SqlitePool, outcome: LifecycleOutcome) -> SubscriptionWebhook {
    let mut result = SubscriptionWebhook {
        answer: Answer::Accept,
        outcome: None,
        live: Vec::new(),
        unsettled: false,
    };
    if let LifecycleOutcome::Apply(batch) = &outcome {
        // One batch: one atomic unit.
        match run_batch(pool, batch.statements()).await {
            Ok(results) => {
                result.unsettled = results
                    .first()
                    .into_iter()
                    .flatten()
                    .any(|row| row.try_get::<i64, _>("unsettled").ok() == Some(1));
                result.live = results
                    .last()
                    .into_iter()
                    .flatten()
                    .filter_map(|row| row.try_get("subscription_id").ok())
                    .collect();
            }
            Err(StorageError::Unavailable) => return answer(Answer::Retry),
        }
    }
    result.outcome = Some(outcome);
    result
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
/// transport to Stripe: it sends the request and returns the body, or
/// `None` on a transport failure.
pub async fn handle_subscription_event(
    pool: &SqlitePool,
    app: SubscriptionApp<'_>,
    raw: &[u8],
    signature_header: &str,
    now: i64,
    fetch: impl AsyncFnOnce(&Request) -> Option<Vec<u8>>,
) -> SubscriptionWebhook {
    let ownership = app.ownership;
    let verified = verify_subscription_event(raw, signature_header, app.secrets, now, ownership);
    let event = match verified {
        Ok(SubscriptionEvent::Lifecycle(event)) => event,
        Ok(SubscriptionEvent::Ignored(_)) => return answer(Answer::Accept),
        Err(error) => return answer(error.answer()),
    };
    // Unit 1, BEFORE the fetch: the customer row and the row's revision.
    let Ok(row) = read_binding(pool, event.customer_id(), event.subscription_id()).await else {
        return answer(Answer::Retry);
    };
    let binding = row
        .as_ref()
        .map(|(user, livemode, revision)| CustomerBinding {
            customer_id: event.customer_id(),
            user_id: user,
            livemode: *livemode,
            revision: *revision,
        });
    // The fresh state: Stripe's answer to the host's own request.
    let Ok(request) = subscription_lookup_request(event.subscription_id()) else {
        return answer(Answer::Retry);
    };
    let Some(body) = fetch(&request).await else {
        return answer(Answer::Retry);
    };
    let fresh = match parse_subscription_from_own_stripe_call(&body, &request, ownership) {
        Ok(fresh) => fresh,
        Err(error) => return answer(error.answer()),
    };
    let outcome = match decide_lifecycle(&event, binding, &fresh, app.known_prices, now) {
        Ok(outcome) => outcome,
        Err(error) => return answer(error.answer()),
    };
    store(pool, outcome).await
}

/// Refreshes one subscription without an event: when [`subscription_payments::access`]
/// answered `RefreshFirst`, or a batch left the row unsettled. Same three
/// steps as a delivery; `now` is for audit only. Returns how a caller
/// should treat the result (`Retry`: the refresh failed, try later).
pub async fn refresh_subscription(
    pool: &SqlitePool,
    app: SubscriptionApp<'_>,
    customer_id: &str,
    subscription_id: &str,
    now: i64,
    fetch: impl AsyncFnOnce(&Request) -> Option<Vec<u8>>,
) -> SubscriptionWebhook {
    let Ok(Some((user, livemode, revision))) =
        read_binding(pool, customer_id, subscription_id).await
    else {
        return answer(Answer::Retry);
    };
    let binding = CustomerBinding {
        customer_id,
        user_id: &user,
        livemode,
        revision,
    };
    let Ok(request) = subscription_lookup_request(subscription_id) else {
        return answer(Answer::Retry);
    };
    let Some(body) = fetch(&request).await else {
        return answer(Answer::Retry);
    };
    let fresh = match parse_subscription_from_own_stripe_call(&body, &request, app.ownership) {
        Ok(fresh) => fresh,
        Err(error) => return answer(error.answer()),
    };
    match decide_refresh(binding, &fresh, app.known_prices, now) {
        Ok(outcome) => store(pool, outcome).await,
        Err(error) => answer(error.answer()),
    }
}
