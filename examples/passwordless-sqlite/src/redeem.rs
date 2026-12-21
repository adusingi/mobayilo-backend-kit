//! One redemption as three D1 units: reserve, compare, redeem batch.
//!
//! No transaction spans the units: the reservation commits on its own, so a
//! counted attempt stays counted whatever happens later. The redeem batch
//! runs in one `BEGIN IMMEDIATE` transaction, as a D1 `batch` does.

use crate::bearer::{decode_hex, new_bearer, now_unix_seconds};
use crate::store::bound;
use crate::{Presented, RedeemOutcome, RedeemRequest};
use passwordless_auth::sql::{self, SessionRotation};
use passwordless_auth::{ChallengeKeys, ReservedRow, Verdict, evaluate, session_digest};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

/// Redeems a code or a link and, on success, returns a new session bearer.
pub async fn redeem_and_rotate(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
) -> RedeemOutcome {
    redeem_inner(pool, keys, request, TestHook::None)
        .await
        .unwrap_or(RedeemOutcome::Refused)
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

/// `None` is a refusal; [`redeem_and_rotate`] gives every refusal the same
/// outcome.
pub(crate) async fn redeem_inner(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
    hook: TestHook,
) -> Option<RedeemOutcome> {
    // Outside tests `TestHook` has only `None`; this irrefutable match states it.
    #[cfg(not(test))]
    let TestHook::None = hook;
    let (app, purpose) = (request.app, request.purpose);
    let pending_digest;
    let confirmation;
    let reserve = match request.presented {
        Presented::Code {
            pending_token,
            code,
        } => {
            pending_digest = session_digest(pending_token);
            sql::reserve_code(app, purpose, &pending_digest, code, now_unix_seconds())
        }
        Presented::Link {
            challenge_id,
            token,
            shown_principal,
            cookie_nonce,
            form_nonce,
        } => {
            confirmation = sql::LinkConfirmation::new(
                challenge_id,
                token,
                shown_principal,
                cookie_nonce,
                form_nonce,
            );
            sql::reserve_link(app, purpose, &confirmation, now_unix_seconds())
        }
    }
    .ok()?;
    // Unit 1: the reservation, committed on its own. No row: nothing to compare.
    let row = bound(reserve.statement())
        .fetch_optional(pool)
        .await
        .ok()??;
    let reservation = reserve.reserved(reserved_row(&row)?).ok()?;
    // Compare, with a clock read after the reservation returned.
    let Verdict::Proven(proposal) = evaluate(keys, reservation, now_unix_seconds()) else {
        return None;
    };
    let bearer = new_bearer().ok()?;
    let new_csrf_state = decode_hex(&bearer.csrf)?;
    let new_token_digest = session_digest(&bearer.token);
    let rotation = SessionRotation {
        new_token_digest: &new_token_digest,
        new_csrf_state: &new_csrf_state,
        requested_expires_at: request.requested_session_expires_at,
    };
    let batch = sql::redeem(proposal, &rotation);
    let [consume, insert, cause] = batch.statements();
    // Unit 2: the redeem batch, as one transaction.
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.ok()?;
    let claimed = bound(&consume).fetch_optional(&mut *tx).await.ok()??;
    let challenge_expiry: i64 = claimed.try_get("expires_at").ok()?;
    #[cfg(test)]
    if matches!(&hook, TestHook::FailAfterConsumption) {
        return None;
    }
    let inserted = bound(&insert).fetch_optional(&mut *tx).await.ok()??;
    let session_expiry: i64 = inserted.try_get("expires_at").ok()?;
    let caused = bound(&cause).execute(&mut *tx).await.ok()?;
    if caused.rows_affected() != 1 {
        return None;
    }
    #[cfg(test)]
    if matches!(&hook, TestHook::FailAfterSessionInsert) {
        return None;
    }
    // A fresh clock after every write and possible lock wait.
    let final_now = now_unix_seconds();
    if challenge_expiry <= final_now || session_expiry <= final_now {
        return None;
    }
    #[cfg(test)]
    if let TestHook::PauseBeforeCommit { reached, release } = hook {
        let _ = reached.send(());
        release.notified().await;
    }
    tx.commit().await.ok()?;
    Some(RedeemOutcome::Authenticated(bearer))
}

/// Reads the columns that the reservation statements return.
pub(crate) fn reserved_row(row: &SqliteRow) -> Option<ReservedRow> {
    Some(ReservedRow {
        identifier: row.try_get("identifier").ok()?,
        principal: row.try_get("principal").ok()?,
        digest: row.try_get("digest").ok()?,
        expires_at: row.try_get("expires_at").ok()?,
        attempts: row.try_get("attempts").ok()?,
        attempt_limit: row.try_get("attempt_limit").ok()?,
        reservation: row.try_get("reservation").ok()?,
    })
}
