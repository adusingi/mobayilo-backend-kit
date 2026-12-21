//! The redemption transaction: consume one challenge and rotate the session.
//!
//! It runs the statements of `passwordless_auth::sql` in one `BEGIN
//! IMMEDIATE` transaction. A D1 host sends the same four redeem statements
//! as one `batch`; see `store::run_batch` and the batch tests.

use crate::bearer::{decode_hex, new_bearer, now_unix_seconds, session_digest};
use crate::store::bound;
use crate::{RedeemOutcome, RedeemRequest, StorageError};
use passwordless_auth::sql::{self, SessionRotation};
use passwordless_auth::{ChallengeKeys, ChallengeRecord, Refusal, Transition, evaluate};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

/// Authoritatively consumes a proof and rotates a currently authorized session.
pub async fn redeem_and_rotate(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
) -> RedeemOutcome {
    redeem_inner(pool, keys, request, TestHook::None).await
}

/// Fault-injection points for the rollback and cancellation tests. Outside
/// tests the only variant is `None`, so production code has no hook.
#[derive(Default)]
pub(crate) enum TestHook {
    #[default]
    None,
    #[cfg(test)]
    FailAfterConsumption,
    #[cfg(test)]
    FailAfterSessionInsert,
    #[cfg(test)]
    PauseBeforeCommit {
        reached: tokio::sync::oneshot::Sender<()>,
        release: std::sync::Arc<tokio::sync::Notify>,
    },
}

pub(crate) async fn redeem_inner(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
    hook: TestHook,
) -> RedeemOutcome {
    // Outside tests `TestHook` has only `None`; this irrefutable match states it.
    #[cfg(not(test))]
    let TestHook::None = hook;
    // Pool::begin_with owns its acquired connection for the Transaction's life.
    let mut tx = match pool.begin_with("BEGIN IMMEDIATE").await {
        Ok(tx) => tx,
        Err(_) => return RedeemOutcome::Unavailable,
    };
    let fresh_now = now_unix_seconds();
    let record =
        match load_challenge(&mut tx, request.app, request.purpose, request.challenge_id).await {
            Ok(Some(record)) => record,
            Ok(None) => return RedeemOutcome::Refused(Refusal::ScopeMismatch),
            Err(_) => return RedeemOutcome::Unavailable,
        };
    match evaluate(
        keys,
        &record,
        request.app,
        request.purpose,
        request.challenge_id,
        request.proof,
        fresh_now,
    ) {
        Transition::Refused(reason) => RedeemOutcome::Refused(reason),
        Transition::Invalid {
            expected_revision,
            next_attempts,
            ..
        } => {
            let updated = bound(&sql::record_wrong_attempt(
                &record,
                expected_revision,
                fresh_now,
            ))
            .fetch_optional(&mut *tx)
            .await;
            let attempts = match updated {
                Ok(Some(row)) => row.try_get::<i64, _>("attempts").ok(),
                _ => None,
            };
            if attempts != Some(i64::from(next_attempts)) {
                return RedeemOutcome::Contended;
            }
            if record.expires_at() <= now_unix_seconds() {
                return RedeemOutcome::Refused(Refusal::Expired);
            }
            match tx.commit().await {
                Ok(()) => RedeemOutcome::InvalidProof {
                    attempts: next_attempts,
                },
                Err(_) => RedeemOutcome::CommitUnknown,
            }
        }
        Transition::Proven(proposal) => {
            let bearer = match new_bearer() {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let Some(new_csrf_state) = decode_hex(&bearer.csrf) else {
                return RedeemOutcome::Unavailable;
            };
            let new_token_digest = session_digest(bearer.token.as_bytes());
            let current_token_digest = session_digest(request.current_session_token.as_bytes());
            let rotation = SessionRotation {
                current_token_digest: &current_token_digest,
                new_token_digest: &new_token_digest,
                new_csrf_state: &new_csrf_state,
                requested_expires_at: request.requested_session_expires_at,
            };
            let [consume, insert, cause, retire] = sql::redeem(&record, &proposal, &rotation);
            match bound(&consume).fetch_optional(&mut *tx).await {
                Ok(Some(_)) => {}
                Ok(None) => {
                    return classify_lost_claim(&mut tx, &record, &current_token_digest, fresh_now)
                        .await;
                }
                Err(_) => return RedeemOutcome::Unavailable,
            }
            #[cfg(test)]
            if matches!(&hook, TestHook::FailAfterConsumption) {
                return RedeemOutcome::Unavailable;
            }
            let replacement_expiry = match bound(&insert).fetch_optional(&mut *tx).await {
                Ok(Some(row)) => match row.try_get::<i64, _>("expires_at") {
                    Ok(value) => value,
                    Err(_) => return RedeemOutcome::Unavailable,
                },
                Ok(None) => return RedeemOutcome::AuthorizationDenied,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            if !matches!(bound(&cause).execute(&mut *tx).await, Ok(result) if result.rows_affected() == 1)
            {
                return RedeemOutcome::Contended;
            }
            #[cfg(test)]
            if matches!(&hook, TestHook::FailAfterSessionInsert) {
                return RedeemOutcome::Unavailable;
            }
            if !matches!(bound(&retire).execute(&mut *tx).await, Ok(result) if result.rows_affected() == 1)
            {
                return RedeemOutcome::AuthorizationDenied;
            }
            // This fresh read occurs after every write and possible lock wait.
            // The replacement expiry is at most the current session's expiry.
            let final_now = now_unix_seconds();
            if record.expires_at() <= final_now || replacement_expiry <= final_now {
                return RedeemOutcome::Refused(Refusal::Expired);
            }
            #[cfg(test)]
            if let TestHook::PauseBeforeCommit { reached, release } = hook {
                let _ = reached.send(());
                release.notified().await;
            }
            match tx.commit().await {
                Ok(()) => RedeemOutcome::Authenticated(bearer),
                Err(_) => RedeemOutcome::CommitUnknown,
            }
        }
    }
}

/// The claim matched no row. Tells a missing browser binding apart from a
/// lost race, for the reply only; the transaction is rolled back either way.
async fn classify_lost_claim(
    tx: &mut Transaction<'_, Sqlite>,
    record: &ChallengeRecord,
    current_token_digest: &[u8; 32],
    now: i64,
) -> RedeemOutcome {
    let binding = sqlx::query(
        r#"SELECT 1 FROM browser_sessions
           WHERE app = ?1 AND principal = ?2 AND token_digest = ?3 AND authorized = 1
             AND retired_at IS NULL AND expires_at > ?4"#,
    )
    .bind(record.app())
    .bind(record.principal())
    .bind(current_token_digest.to_vec())
    .bind(now)
    .fetch_optional(&mut **tx)
    .await;
    match binding {
        Ok(Some(_)) => RedeemOutcome::Contended,
        Ok(None) => RedeemOutcome::AuthorizationDenied,
        Err(_) => RedeemOutcome::Unavailable,
    }
}

async fn load_challenge(
    tx: &mut Transaction<'_, Sqlite>,
    app: &str,
    purpose: &str,
    identifier: &str,
) -> Result<Option<ChallengeRecord>, StorageError> {
    let row = bound(&sql::select_challenge(app, purpose, identifier))
        .fetch_optional(&mut **tx)
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let code: Vec<u8> = row
        .try_get("code_digest")
        .map_err(|_| StorageError::InvalidRecord)?;
    let link: Vec<u8> = row
        .try_get("link_digest")
        .map_err(|_| StorageError::InvalidRecord)?;
    let revision: i64 = row
        .try_get("revision")
        .map_err(|_| StorageError::InvalidRecord)?;
    let attempts: i64 = row
        .try_get("attempts")
        .map_err(|_| StorageError::InvalidRecord)?;
    let attempt_limit: i64 = row
        .try_get("attempt_limit")
        .map_err(|_| StorageError::InvalidRecord)?;
    ChallengeRecord::restore(
        row.try_get("app")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("principal")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("purpose")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("identifier")
            .map_err(|_| StorageError::InvalidRecord)?,
        u64::try_from(revision).map_err(|_| StorageError::InvalidRecord)?,
        code.try_into().map_err(|_| StorageError::InvalidRecord)?,
        link.try_into().map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("expires_at")
            .map_err(|_| StorageError::InvalidRecord)?,
        u32::try_from(attempts).map_err(|_| StorageError::InvalidRecord)?,
        u32::try_from(attempt_limit).map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("consumed_at")
            .map_err(|_| StorageError::InvalidRecord)?,
    )
    .map(Some)
    .map_err(|_| StorageError::InvalidRecord)
}
