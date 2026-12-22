//! L2 (final sign-in review): the code policy is given once. The value that
//! builds the issue batch is the only source of the code limit, so an email
//! carries a code exactly when the stored challenge compares code guesses.

use super::*;
use crate::store::bound;
use passwordless_auth::sql::{self, SendSubject};
use passwordless_auth::{CodePolicy, SendDecision, issue, session_digest};

/// Runs the crate's issue batch for `victim` with `limits` in the
/// [`SendSubject`], then decides. Returns whether the email carries a code
/// and whether a code guess from the asking browser is reserved (and so
/// compared).
async fn mailed_and_guessable(pool: &SqlitePool, limits: SendLimits) -> (bool, bool) {
    let keys = keys();
    let now = now_unix_seconds();
    let policy = ChallengePolicy::default();
    let new = issue(&keys, policy, "app-a", "victim", "sign-in", now).unwrap();
    let address = keys.limit_subject("app-a", "address", "victim");
    let client = keys.limit_subject("app-a", "client", "attacker");
    let send = SendSubject {
        limits,
        address_digest: &address,
        client_digest: &client,
        network_digest: &client,
    };
    let statements = sql::issue(new.record(), &send, None);
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let rows = bound(&statements[0]).fetch_all(&mut *tx).await.unwrap();
    let with_code: Vec<i64> = rows
        .iter()
        .map(|row| sqlx::Row::get(row, "with_code"))
        .collect();
    bound(&statements[1]).execute(&mut *tx).await.unwrap();
    bound(&statements[2]).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let SendDecision::Send(delivery) = new.decide::<()>(Ok(&with_code)) else {
        panic!("the first email is sent");
    };
    let mailed = delivery.secrets().code().is_some();
    let pending = session_digest(delivery.pending().token());
    let reserve = sql::reserve_code("app-a", "sign-in", &pending, "000000", now).unwrap();
    let guessable = bound(reserve.statement())
        .fetch_optional(pool)
        .await
        .unwrap()
        .is_some();
    (mailed, guessable)
}

#[tokio::test]
async fn l2_the_issue_batch_alone_decides_whether_a_code_exists() {
    let rationed = SendLimits::default();
    let link_only = rationed.with_code_policy(CodePolicy::LinkOnly);
    for (limits, expected) in [(rationed, (true, true)), (link_only, (false, false))] {
        let fixture = Fixture::new("l2-policy").await;
        let got = mailed_and_guessable(&fixture.first, limits).await;
        assert_eq!(got, expected, "{:?}", limits.code_policy());
    }
}
