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
        past_due_since,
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
