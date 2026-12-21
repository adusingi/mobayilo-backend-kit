//! Statements for the send limits and for housekeeping.

use super::{Statement, Value};
use crate::SendLimits;
use crate::limits::DAY;

/// Records one sign-in email, only if no limit is reached: the four counts
/// and the insert are one statement, so parallel requests cannot pass a
/// limit together. Windows slide: the last 3 600 and 86 400 seconds.
/// `?1` app, `?2` address digest, `?3` client digest, `?4` now,
/// `?5` address per hour, `?6` address per day, `?7` client per hour,
/// `?8` client per day. One row written means "send"; see
/// [`SendLimits::decide`].
pub const RECORD_SEND: &str = "INSERT INTO passwordless_sends \
(app, address_digest, client_digest, sent_at) SELECT ?1, ?2, ?3, ?4 \
WHERE (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND address_digest = ?2 AND sent_at > ?4 - 3600) < ?5 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND address_digest = ?2 AND sent_at > ?4 - 86400) < ?6 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND client_digest = ?3 AND sent_at > ?4 - 3600) < ?7 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND client_digest = ?3 AND sent_at > ?4 - 86400) < ?8";

/// Housekeeping: deletes challenges that expired before `?1`. A replay of a
/// deleted challenge finds no row and is refused.
pub const PRUNE_CHALLENGES: &str = "DELETE FROM passwordless_challenges WHERE expires_at < ?1";

/// Housekeeping: deletes sends before `?1`; they no longer count.
pub const PRUNE_SENDS: &str = "DELETE FROM passwordless_sends WHERE sent_at < ?1";

/// [`RECORD_SEND`] with its parameters. Make the digests with
/// [`crate::ChallengeKeys::limit_subject`], with the kinds `address` and
/// `client`.
pub fn record_send<'a>(
    limits: SendLimits,
    app: &'a str,
    address_digest: &'a [u8; 32],
    client_digest: &'a [u8; 32],
    now: i64,
) -> Statement<'a> {
    Statement::new(
        RECORD_SEND,
        vec![
            Value::Text(app),
            Value::Blob(address_digest),
            Value::Blob(client_digest),
            Value::Integer(now),
            Value::Integer(i64::from(limits.address_per_hour())),
            Value::Integer(i64::from(limits.address_per_day())),
            Value::Integer(i64::from(limits.client_per_hour())),
            Value::Integer(i64::from(limits.client_per_day())),
        ],
    )
}

/// The two housekeeping statements; run them now and then (for example
/// from a cron trigger). Rows older than one day before `now` go.
pub fn prune(now: i64) -> [Statement<'static>; 2] {
    let before = Value::Integer(now.saturating_sub(DAY));
    [
        Statement::new(PRUNE_CHALLENGES, vec![before]),
        Statement::new(PRUNE_SENDS, vec![before]),
    ]
}
