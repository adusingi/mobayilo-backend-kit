//! R-M1: one application sells top-ups and subscriptions with ONE
//! ownership marker and two webhook endpoints. Stripe sends every event of
//! the account to both endpoints (each in its own API version). Neither
//! endpoint may answer 5xx or 4xx for an event of the other product.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event, handle_topup_webhook};
use stripe_protocol::Answer;
use subscription_payments::CheckoutRequest;
use subscription_payments::sql::insert_customer;

const DAHLIA: &str = "2026-08-26.dahlia";
const TOPUP_VERSION: &str = "2024-06-20";

fn marker() -> Value {
    json!({"application_owner": "example_app"})
}

/// The subscription Checkout Session that `subscription_payments::checkout_request`
/// makes: its marker is on the session too.
fn subscription_session(payment_status: &str) -> Value {
    json!({"object": "checkout.session", "id": "cs_sub", "mode": "subscription",
        "metadata": marker(), "client_reference_id": "user_42", "customer": "cus_user",
        "payment_intent": null, "subscription": "sub_1", "amount_total": 1500,
        "currency": "usd", "livemode": false, "status": "complete",
        "payment_status": payment_status, "url": null})
}

fn subscription_object(status: &str) -> Value {
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": NOW - 10, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": NOW - 10, "current_period_end": NOW + 2_592_000}]}})
}

/// Every event of a subscription signup and of a top-up, as (type, object).
fn every_event() -> Vec<(&'static str, Value)> {
    let invoice_charge = json!({"object": "charge", "id": "ch_inv", "livemode": false,
        "paid": true, "captured": true, "amount": 1500, "amount_captured": 1500,
        "amount_refunded": 0, "currency": "usd", "payment_intent": "pi_inv"});
    let mut refunded_invoice = invoice_charge.clone();
    refunded_invoice["amount_refunded"] = json!(1500);
    let setup_session = json!({"object": "checkout.session", "id": "cs_setup",
        "mode": "setup", "metadata": marker(), "client_reference_id": "user_42",
        "customer": "cus_user", "payment_intent": null, "amount_total": null,
        "currency": null, "livemode": false, "status": "complete",
        "payment_status": "no_payment_required", "url": null});
    let mut no_purchase = session("paid");
    no_purchase["id"] = json!("cs_other");
    no_purchase["metadata"] = marker();
    vec![
        // The subscription signup, with and without a trial.
        (
            "customer.created",
            json!({"object": "customer", "id": "cus_user",
            "metadata": {"user_id": "user_42", "application_owner": "example_app"}}),
        ),
        ("checkout.session.completed", subscription_session("paid")),
        (
            "checkout.session.completed",
            subscription_session("no_payment_required"),
        ),
        ("checkout.session.expired", {
            let mut expired = subscription_session("unpaid");
            expired["status"] = json!("expired");
            expired
        }),
        ("checkout.session.completed", setup_session),
        (
            "customer.subscription.created",
            subscription_object("incomplete"),
        ),
        (
            "invoice.paid",
            json!({"object": "invoice", "id": "in_1", "subscription": "sub_1"}),
        ),
        (
            "payment_intent.succeeded",
            json!({"object": "payment_intent", "id": "pi_inv"}),
        ),
        ("charge.succeeded", invoice_charge),
        (
            "customer.subscription.updated",
            subscription_object("active"),
        ),
        ("charge.refunded", refunded_invoice),
        // A session of this application in payment mode that no top-up made.
        ("checkout.session.completed", no_purchase),
        // The top-up.
        ("checkout.session.completed", session("paid")),
        (
            "payment_intent.succeeded",
            json!({"object": "payment_intent", "id": "pi_1"}),
        ),
    ]
}

#[tokio::test]
async fn r_m1_both_endpoints_accept_every_event_of_the_other_product() {
    // The real subscription Checkout request writes the same marker on the
    // session, as the fixture above does.
    let request = subscription_payments::checkout_request(CheckoutRequest {
        customer_id: "cus_user",
        user_id: "user_42",
        price_id: "price_pro",
        currency: "usd",
        trial_days: None,
        origin: ReturnOrigin::ProductionHttps("https://app.example"),
        success_path: "/ok",
        cancel_path: "/no",
        ownership: OWNER,
        attempt_id: "attempt_1",
    })
    .unwrap();
    assert!(
        request
            .body
            .contains("&metadata%5Bapplication_owner%5D=example_app")
    );
    let db = file_db(1).await;
    let pool = &db.pools[0];
    run(pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    let app = SubscriptionApp {
        secrets: &[SECRET],
        ownership: OWNER,
        known_prices: &["price_pro"],
    };
    for (index, (kind, object)) in every_event().into_iter().enumerate() {
        let id = format!("evt_{index}");
        let raw = event(&id, kind, TOPUP_VERSION, object.clone());
        let topup = handle_topup_webhook(pool, &raw, &sign(&raw), &[SECRET], OWNER, NOW).await;
        assert_eq!(
            topup.answer,
            Answer::Accept,
            "top-up endpoint, {kind} {object}"
        );

        let raw = event(&id, kind, DAHLIA, object.clone());
        let fresh = subscription_object("active").to_string().into_bytes();
        let fetch = async |_: &stripe_protocol::Request| Some((200, fresh.clone()));
        let header = sign(&raw);
        let subscription = handle_subscription_event(pool, app, &raw, &header, NOW, fetch);
        let answer = subscription.await.answer;
        assert_eq!(
            answer,
            Answer::Accept,
            "subscription endpoint, {kind} {object}"
        );
    }
    assert_eq!(
        check_ledger(pool).await,
        UNITS,
        "the top-up is credited once"
    );
}
