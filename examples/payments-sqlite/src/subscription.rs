//! The reference subscription webhook handler: what a Worker does with D1.
//! Three atomic units at most: read the customer row, fetch the fresh
//! subscription from Stripe (no database), run one batch.

use crate::{StorageError, run, run_batch};
use sqlx::{Row, SqlitePool};
use stripe_protocol::{Answer, Ownership, Request};
use subscription_payments::sql::select_customer;
use subscription_payments::{
    CustomerBinding, LifecycleOutcome, SubscriptionEvent, decide_lifecycle,
    parse_subscription_response, subscription_lookup_request, verify_subscription_event,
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
}

fn answer(answer: Answer) -> SubscriptionWebhook {
    SubscriptionWebhook {
        answer,
        outcome: None,
        live: Vec::new(),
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
    // Unit 1: the host's own customer row, by the verified customer id.
    let Ok(rows) = run(pool, &select_customer(event.customer_id())).await else {
        return answer(Answer::Retry);
    };
    let row = rows.first().and_then(|row| {
        let user: String = row.try_get("user_id").ok()?;
        let livemode: i64 = row.try_get("livemode").ok()?;
        Some((user, livemode == 1))
    });
    let binding = row.as_ref().map(|(user, livemode)| CustomerBinding {
        customer_id: event.customer_id(),
        user_id: user,
        livemode: *livemode,
    });
    // The fresh state: Stripe's answer to the host's own request.
    let Ok(request) = subscription_lookup_request(event.subscription_id()) else {
        return answer(Answer::Retry);
    };
    let Some(body) = fetch(&request).await else {
        return answer(Answer::Retry);
    };
    let fresh = match parse_subscription_response(&body, &request, ownership) {
        Ok(fresh) => fresh,
        Err(error) => return answer(error.answer()),
    };
    let outcome = match decide_lifecycle(&event, binding, &fresh, app.known_prices, now) {
        Ok(outcome) => outcome,
        Err(error) => return answer(error.answer()),
    };
    let mut live = Vec::new();
    if let LifecycleOutcome::Apply(batch) = &outcome {
        // Unit 2: one batch.
        match run_batch(pool, batch.statements()).await {
            Ok(results) => {
                live = results
                    .last()
                    .into_iter()
                    .flatten()
                    .filter_map(|row| row.try_get("subscription_id").ok())
                    .collect();
            }
            Err(StorageError::Unavailable) => return answer(Answer::Retry),
        }
    }
    SubscriptionWebhook {
        answer: Answer::Accept,
        outcome: Some(outcome),
        live,
    }
}
