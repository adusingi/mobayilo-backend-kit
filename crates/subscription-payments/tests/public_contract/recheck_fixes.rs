//! Tests for the findings of the second-round review (R-M2, R-M3, R-L3).

use super::*;

const DAY: i64 = 86_400;

fn row(status: Status, past_due_since: Option<i64>) -> StoredSubscription {
    StoredSubscription {
        subscription_id: "sub_1".into(),
        customer_id: "cus_user".into(),
        price_id: "price_pro".into(),
        status,
        current_period_end: NOW + 60 * DAY,
        trial_used: false,
        unsettled: false,
        held: false,
        past_due_since,
        // A recent write: inside the window or the recheck interval.
        written_at: NOW + i64::from(MAX_PAST_DUE_GRACE_DAYS) * DAY,
    }
}

#[test]
fn r_m3_past_due_grants_only_inside_the_owner_window() {
    let failed = [row(Status::PastDue, Some(NOW))];
    let default = PastDuePolicy::default();
    assert_eq!(default, PastDuePolicy::Grace { days: 7 });
    assert_eq!(access(&failed, NOW + 6 * DAY, 0, default), Access::Granted);
    assert_eq!(access(&failed, NOW + 7 * DAY, 0, default), Access::Denied);
    assert_eq!(access(&failed, NOW, 0, PastDuePolicy::Deny), Access::Denied);
    // Never unlimited: a larger window counts as the maximum.
    let long = PastDuePolicy::Grace { days: u8::MAX };
    let max = i64::from(MAX_PAST_DUE_GRACE_DAYS) * DAY;
    assert_eq!(access(&failed, NOW + max - 1, 0, long), Access::Granted);
    assert_eq!(access(&failed, NOW + max, 0, long), Access::Denied);
    // A past_due row without its start cannot decide: refresh, never deny.
    let unknown = [row(Status::PastDue, None)];
    assert_eq!(access(&unknown, NOW, 0, default), Access::RefreshFirst);
}

#[test]
fn r_m2_an_unsettled_row_asks_for_a_refresh_and_never_decides() {
    for status in [Status::Active, Status::Unpaid, Status::Incomplete] {
        let mut unsettled = row(status, None);
        unsettled.unsettled = true;
        let result = access(&[unsettled.clone()], NOW, 0, PastDuePolicy::default());
        assert_eq!(result, Access::RefreshFirst, "{status:?}");
        // Another subscription that grants still grants.
        let mut other = row(Status::Active, None);
        other.subscription_id = "sub_2".into();
        let both = [unsettled, other];
        assert_eq!(
            access(&both, NOW, 0, PastDuePolicy::default()),
            Access::Granted
        );
    }
    let mut canceled = row(Status::Canceled, None);
    canceled.unsettled = true;
    assert_eq!(
        access(&[canceled], NOW, 0, PastDuePolicy::default()),
        Access::Denied
    );
}

#[test]
fn r_l3_a_cancellation_applies_whatever_the_item_shape() {
    let mut two = subscription("sub_1", "canceled", NOW - 10);
    two["items"]["data"][0]["quantity"] = json!(2);
    let mut second = two["items"]["data"][0].clone();
    second["price"]["id"] = json!("price_unknown");
    let mut many = two.clone();
    many["items"]["data"].as_array_mut().unwrap().push(second);
    let event = verified("evt_end", "customer.subscription.deleted", NOW, two.clone());
    for (status, object) in [("canceled", &two), ("canceled", &many)] {
        assert_eq!(
            applied_status(&decide(&event, object)).as_deref(),
            Some(status)
        );
    }
    let mut expired = two.clone();
    expired["status"] = json!("incomplete_expired");
    assert_eq!(
        applied_status(&decide(&event, &expired)).as_deref(),
        Some("incomplete_expired")
    );
    // A live subscription of that shape stays unsupported (2xx, alert).
    let mut live = two;
    live["status"] = json!("active");
    assert!(matches!(fetch(&live), Err(Error::Unsupported)));
}

#[test]
fn r_n3_customer_request_debug_prints_no_email() {
    let input = CustomerRequest {
        user_id: "user_42",
        email: "person@example.com",
        ownership: OWNER,
        attempt: 1,
    };
    let printed = format!("{input:?}");
    assert!(!printed.contains("person") && printed.contains("email_bytes: 18"));
}

#[test]
fn r_n6_a_refused_customer_request_can_be_corrected_under_a_new_key() {
    let request = |email: &'static str, attempt: u32| {
        customer_request(CustomerRequest {
            user_id: "user_42",
            email,
            ownership: OWNER,
            attempt,
        })
    };
    let first = request("first@example.com", 1).unwrap();
    let retry = request("first@example.com", 1).unwrap();
    assert_eq!(first.idempotency_key, retry.idempotency_key, "one customer");
    assert_eq!(
        first.idempotency_key.as_deref(),
        Some("example_app_customer_user_42_1")
    );
    let corrected = request("fixed@example.com", 2).unwrap();
    assert_ne!(first.idempotency_key, corrected.idempotency_key);
    assert!(matches!(
        request("first@example.com", 0),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn p_n_a_terminal_subscription_without_items_is_applied() {
    for status in ["canceled", "incomplete_expired"] {
        let mut ended = subscription("sub_1", status, NOW - 10);
        ended["items"]["data"] = json!([]);
        ended["ended_at"] = json!(NOW - 5);
        let event = verified(
            "evt_end",
            "customer.subscription.deleted",
            NOW,
            ended.clone(),
        );
        assert_eq!(
            applied_status(&decide(&event, &ended)).as_deref(),
            Some(status)
        );
    }
    // A live subscription without items stays unsupported (2xx, alert).
    let mut live = subscription("sub_1", "active", NOW - 10);
    live["items"]["data"] = json!([]);
    assert!(matches!(fetch(&live), Err(Error::Unsupported)));
}

#[test]
fn f2_a_denied_past_due_row_asks_for_a_refresh_once_a_day_after_its_last_write() {
    let mut failed = row(Status::PastDue, Some(NOW));
    failed.written_at = NOW + 10 * DAY;
    let at =
        |row: &StoredSubscription, now, policy| access(std::slice::from_ref(row), now, 0, policy);
    let week = PastDuePolicy::default();
    let recheck = NOW + 10 * DAY + PAST_DUE_RECHECK_SECONDS;
    assert_eq!(PAST_DUE_RECHECK_SECONDS, DAY);
    assert_eq!(
        at(&failed, NOW + 6 * DAY, week),
        Access::Granted,
        "inside the window"
    );
    assert_eq!(
        at(&failed, recheck, week),
        Access::Denied,
        "written a day ago at most"
    );
    assert_eq!(at(&failed, recheck + 1, week), Access::RefreshFirst);
    assert_eq!(
        at(&failed, recheck + 1, PastDuePolicy::Deny),
        Access::RefreshFirst
    );
    // A held row never asks, and an `unpaid` row is denied as before.
    failed.held = true;
    assert_eq!(at(&failed, recheck + 1, week), Access::Denied);
    failed.held = false;
    failed.status = Status::Unpaid;
    assert_eq!(at(&failed, recheck + 1, week), Access::Denied);
}
