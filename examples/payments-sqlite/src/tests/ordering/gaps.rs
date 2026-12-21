//! The ordering proof on the cases the third review found uncovered
//! (P-N4): a price change, a cancellation and its reactivation in one
//! period, a terminal state, and refreshes that interleave with
//! deliveries.

use super::*;

const UPDATED: &str = "customer.subscription.updated";

#[tokio::test]
async fn p_n4_a_price_change_in_one_period_settles_on_the_new_price() {
    let timeline = [at("active", 0), State("active", 0, "price_team", false)];
    let deliveries = [(UPDATED, 0), (UPDATED, 1), (UPDATED, 0)];
    let (schedules, unsettled) = check(&timeline, &deliveries, None).await;
    assert_eq!(schedules, 4200);
    assert!(unsettled < schedules, "{unsettled}");
}

#[tokio::test]
async fn p_n4_a_cancellation_and_its_reactivation_keep_a_payer_in() {
    let canceling = State("active", 0, "price_pro", true);
    let timeline = [at("active", 0), canceling, at("active", 0)];
    let deliveries = [(UPDATED, 0), (UPDATED, 1), (UPDATED, 2)];
    let (schedules, unsettled) = check(&timeline, &deliveries, Some(1_500)).await;
    assert_eq!(schedules, 1_500);
    assert!(unsettled < schedules, "{unsettled}");
}

#[tokio::test]
async fn p_n4_a_cancellation_after_a_failure_is_final_in_every_order() {
    let timeline = [at("active", 0), at("past_due", 1), at("canceled", 1)];
    let deliveries = [
        (UPDATED, 0),
        (UPDATED, 1),
        ("customer.subscription.deleted", 2),
        (UPDATED, 1),
    ];
    let (schedules, _) = check(&timeline, &deliveries, Some(1_500)).await;
    assert_eq!(schedules, 1_500);
}

#[tokio::test]
async fn p_n4_refreshes_that_interleave_with_deliveries() {
    let timeline = [at("active", 0), at("unpaid", 0)];
    let deliveries = [(UPDATED, 0), (UPDATED, 1), (REFRESH, 1), (REFRESH, 1)];
    let (schedules, unsettled) = check(&timeline, &deliveries, Some(1_500)).await;
    assert_eq!(schedules, 1_500);
    assert!(unsettled < schedules, "{unsettled}");
}
