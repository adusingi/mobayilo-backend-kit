//! Every failure before commit leaves no consumed challenge and no new session.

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
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
        let result = redeem_inner(
            &fixture.first,
            &keys(),
            request(&record, Proof::Code(secrets.code()), &session),
            hook,
        )
        .await;
        assert!(matches!(result, RedeemOutcome::Unavailable));
        assert_eq!(counts(&fixture.first, &record).await, (0, 1, 0));
    }
}

#[tokio::test]
async fn authorization_and_unique_cause_failures_roll_back_success_mutations() {
    let unauthorized = Fixture::new("authorization-rollback").await;
    let (record, secrets, session) = prepared(&unauthorized, Duration::from_secs(60)).await;
    sqlx::query("UPDATE browser_sessions SET authorized = 0")
        .execute(&unauthorized.first)
        .await
        .unwrap();
    let denied = redeem_and_rotate(
        &unauthorized.first,
        &keys(),
        request(&record, Proof::Code(secrets.code()), &session),
    )
    .await;
    assert!(matches!(denied, RedeemOutcome::AuthorizationDenied));
    assert_eq!(counts(&unauthorized.first, &record).await, (0, 1, 0));

    let insertion = Fixture::new("insertion-rollback").await;
    let (record, secrets, session) = prepared(&insertion, Duration::from_secs(60)).await;
    let old_session_id: i64 =
        sqlx::query_scalar("SELECT id FROM browser_sessions WHERE retired_at IS NULL")
            .fetch_one(&insertion.first)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO authentication_causes(app, challenge_id, session_id) VALUES (?, ?, ?)",
    )
    .bind("app-a")
    .bind(record.identifier())
    .bind(old_session_id)
    .execute(&insertion.first)
    .await
    .unwrap();
    let refused = redeem_and_rotate(
        &insertion.first,
        &keys(),
        request(&record, Proof::Link(secrets.link_token()), &session),
    )
    .await;
    assert!(matches!(refused, RedeemOutcome::Contended));
    let consumed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM passwordless_challenges WHERE identifier = ? AND consumed_at IS NOT NULL",
    )
    .bind(record.identifier())
    .fetch_one(&insertion.first)
    .await
    .unwrap();
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM browser_sessions WHERE app = 'app-a' AND retired_at IS NULL",
    )
    .fetch_one(&insertion.first)
    .await
    .unwrap();
    assert_eq!((consumed, active), (0, 1));
}

#[tokio::test]
async fn cancellation_before_commit_returns_no_bearer_and_this_run_rolls_back() {
    let fixture = Fixture::new("cancel").await;
    let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
    let (reached_tx, reached_rx) = tokio::sync::oneshot::channel();
    let release = Arc::new(tokio::sync::Notify::new());
    let task = tokio::spawn({
        let pool = fixture.first.clone();
        let record_id = record.identifier().to_owned();
        let code = secrets.code().to_owned();
        let token = session.token().to_owned();
        let release = Arc::clone(&release);
        async move {
            redeem_inner(
                &pool,
                &keys(),
                RedeemRequest {
                    app: "app-a",
                    purpose: "sign-in",
                    challenge_id: &record_id,
                    proof: Proof::Code(&code),
                    current_session_token: &token,
                    requested_session_expires_at: now_unix_seconds() + 600,
                },
                TestHook::PauseBeforeCommit {
                    reached: reached_tx,
                    release,
                },
            )
            .await
        }
    });
    reached_rx.await.unwrap();
    task.abort();
    let _ = task.await;
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if counts(&fixture.second, &record).await == (0, 1, 0) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
