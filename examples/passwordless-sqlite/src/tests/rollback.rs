//! Every failure in the redeem batch leaves no consumed challenge and no
//! new session; the reserved attempt stays counted.

use super::*;
use crate::redeem::{TestHook, redeem_inner};
use crate::{RedeemOutcome, redeem_and_rotate};
use std::sync::Arc;

#[tokio::test]
async fn failures_after_consumption_or_session_insert_roll_back_everything() {
    for hook in [
        TestHook::FailAfterConsumption,
        TestHook::FailAfterSessionInsert,
    ] {
        let fixture = Fixture::new("rollback").await;
        let issued = prepared(&fixture, Duration::from_secs(60)).await;
        let result = redeem_inner(
            &fixture.first,
            &keys(),
            code(&issued, issued.secrets.code().unwrap()),
            hook,
        )
        .await;
        assert!(result.is_none(), "the failure is a refusal");
        assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
        assert_eq!(
            attempts(&fixture.first, &issued).await,
            1,
            "the slot stays spent"
        );
    }
}

#[tokio::test]
async fn a_unique_cause_failure_rolls_back_the_claim_and_the_session() {
    let fixture = Fixture::new("insertion-rollback").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let session_id: i64 = sqlx::query_scalar(
        "INSERT INTO browser_sessions (app, principal, token_digest, csrf_state, authorized, \
         expires_at, authenticated_at) VALUES ('app-a', 'principal-a', ?1, ?1, 1, ?2, 0) \
         RETURNING id",
    )
    .bind(vec![3_u8; 32])
    .bind(now_unix_seconds() + 600)
    .fetch_one(&fixture.first)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO authentication_causes(app, challenge_id, session_id) VALUES (?, ?, ?)",
    )
    .bind("app-a")
    .bind(issued.record.identifier())
    .bind(session_id)
    .execute(&fixture.first)
    .await
    .unwrap();
    let page = confirm(&fixture.first, &issued).await;
    let refused = redeem_and_rotate(&fixture.first, &keys(), link(&issued, &page)).await;
    assert!(matches!(refused, RedeemOutcome::Refused));
    assert_eq!(counts(&fixture.first, &issued).await, (0, 1, 1));
}

#[tokio::test]
async fn cancellation_before_commit_returns_no_bearer_and_this_run_rolls_back() {
    let fixture = Fixture::new("cancel").await;
    let issued = prepared(&fixture, Duration::from_secs(60)).await;
    let (reached_tx, reached_rx) = tokio::sync::oneshot::channel();
    let release = Arc::new(tokio::sync::Notify::new());
    let task = tokio::spawn({
        let pool = fixture.first.clone();
        let code = issued.secrets.code().unwrap().to_owned();
        let token = issued.pending.token().to_owned();
        let release = Arc::clone(&release);
        async move {
            redeem_inner(
                &pool,
                &keys(),
                with_browser(&token, &code),
                TestHook::PauseBeforeCommit {
                    reached: reached_tx,
                    release,
                },
            )
            .await
            .is_some()
        }
    });
    reached_rx.await.unwrap();
    task.abort();
    let _ = task.await;
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if counts(&fixture.second, &issued).await == (0, 0, 0) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
