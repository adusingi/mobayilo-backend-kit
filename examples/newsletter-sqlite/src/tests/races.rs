//! Requests at the same time on two connections to one SQLite file.

use super::*;

/// The same subscribe on both connections at the same time.
async fn both(fixture: &Fixture, address: &str, now: i64) -> (Option<String>, Option<String>) {
    tokio::join!(
        sign_up(&fixture.first, address, None, now),
        sign_up(&fixture.second, address, None, now),
    )
}

#[tokio::test]
async fn two_subscribes_at_the_same_time_cause_one_email() {
    let fixture = Fixture::new("race-new").await;
    for round in 0..40 {
        let address = format!("p{round}@example.com");
        let (a, b) = both(&fixture, &address, NOW).await;
        assert_eq!(
            usize::from(a.is_some()) + usize::from(b.is_some()),
            1,
            "round {round}"
        );
        // The token that went out is the one that confirms.
        let token = a.or(b).unwrap();
        assert_eq!(
            confirm_post(&fixture.second, &token, NOW + 1).await,
            ConfirmDecision::Confirmed
        );
    }
}

#[tokio::test]
async fn two_repeats_of_a_pending_address_at_the_same_time_cause_one_email() {
    let fixture = Fixture::new("race-pending").await;
    for round in 0..40 {
        let address = format!("p{round}@example.com");
        sign_up(&fixture.first, &address, None, NOW).await.unwrap();
        let (a, b) = both(&fixture, &address, NOW + 600).await;
        assert_eq!(
            usize::from(a.is_some()) + usize::from(b.is_some()),
            1,
            "round {round}"
        );
        let sends: (i64, Option<i64>) = sqlx::query_as(
            "SELECT sent_at_1, sent_at_2 FROM newsletter_subscribers WHERE address = ?1",
        )
        .bind(&address)
        .fetch_one(&fixture.first)
        .await
        .unwrap();
        assert_eq!(sends, (NOW + 600, Some(NOW)));
    }
}

#[tokio::test]
async fn a_confirm_and_an_unsubscribe_at_the_same_time_end_unsubscribed() {
    let fixture = Fixture::new("race-confirm").await;
    for round in 0..40 {
        let address = format!("p{round}@example.com");
        let token = sign_up(&fixture.first, &address, None, NOW).await.unwrap();
        let (id, _, _) = row(&fixture.first, &address).await.unwrap();
        let query = unsubscribe_query(id);
        let (decision, _) = tokio::join!(
            confirm_post(&fixture.first, &token, NOW + 1),
            unsubscribe_post(&fixture.second, &query, NOW + 1),
        );
        assert!(matches!(
            decision,
            ConfirmDecision::Confirmed | ConfirmDecision::LinkDoesNotWork
        ));
        assert_eq!(
            row(&fixture.first, &address).await.unwrap().1,
            "unsubscribed",
            "round {round}"
        );
    }
}
