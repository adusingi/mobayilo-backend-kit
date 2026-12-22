//! Statements for the send limits and for housekeeping.

use super::{Statement, Value};
use crate::limits::DAY;
use crate::{ChallengeRecord, Error, SendLimits};

/// Issue, step 1: records one sign-in email, only if no limit of
/// [`SendLimits`] is reached, and decides whether it carries a code: the
/// counts and the insert are one statement, so parallel requests cannot
/// pass a limit together. Windows slide: the last 3 600 and 86 400 seconds.
/// `?1` app, `?2` address digest, `?3` client digest, `?4` now,
/// `?5` identifier of the new challenge, `?6` principal digest,
/// `?7` address and client per hour, `?8` address and client per day,
/// `?9` client per hour, `?10` client per day, `?11` code mails per address
/// and per principal per day, `?12` mails per address per day, `?13` code
/// mails of the whole app per hour, `?14` network digest, `?15` mails per
/// network per day. With [`crate::CodePolicy::LinkOnly`]
/// the builder binds 0 for `?11` and `?13`, so no send carries a code.
/// Returns `with_code`: no row means "refuse"; see [`crate::IssuedChallenge::decide`].
///
/// The unary `+` in `+with_code = 1` of the two code counts per address and
/// per principal keeps SQLite from the index `passwordless_sends_codes`
/// there (review 20, H1): without statistics (D1 runs no `ANALYZE` by
/// itself) it ties with the address and principal indexes, and SQLite took
/// it, so each send read every code mail of the app in the last day. The
/// app-wide count keeps that index.
pub const RECORD_SEND: &str = "INSERT INTO passwordless_sends \
(app, address_digest, client_digest, principal_digest, sent_at, challenge_id, with_code, \
network_digest) \
SELECT ?1, ?2, ?3, ?6, ?4, ?5, \
(SELECT count(*) FROM passwordless_sends WHERE app = ?1 AND address_digest = ?2 \
AND +with_code = 1 AND sent_at > ?4 - 86400) < ?11 \
AND (SELECT count(*) FROM passwordless_sends WHERE app = ?1 AND principal_digest = ?6 \
AND +with_code = 1 AND sent_at > ?4 - 86400) < ?11 \
AND (SELECT count(*) FROM passwordless_sends WHERE app = ?1 \
AND with_code = 1 AND sent_at > ?4 - 3600) < ?13, ?14 \
WHERE (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND address_digest = ?2 AND client_digest = ?3 AND sent_at > ?4 - 3600) < ?7 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND address_digest = ?2 AND client_digest = ?3 AND sent_at > ?4 - 86400) < ?8 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND client_digest = ?3 AND sent_at > ?4 - 3600) < ?9 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND client_digest = ?3 AND sent_at > ?4 - 86400) < ?10 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND address_digest = ?2 AND sent_at > ?4 - 86400) < ?12 \
AND (SELECT count(*) FROM passwordless_sends \
WHERE app = ?1 AND network_digest = ?14 AND sent_at > ?4 - 86400) < ?15 \
RETURNING with_code";

/// Housekeeping: deletes challenges that expired before `?1`. A replay of a
/// deleted challenge finds no row and is refused.
pub const PRUNE_CHALLENGES: &str = "DELETE FROM passwordless_challenges WHERE expires_at < ?1";

/// Housekeeping: deletes sends before `?1`; they no longer count.
pub const PRUNE_SENDS: &str = "DELETE FROM passwordless_sends WHERE sent_at < ?1";

/// Housekeeping, before [`PRUNE_BROWSER_SESSIONS`]: deletes the
/// authentication causes of the sessions that it deletes (the foreign key
/// needs them gone first). `?1` the cut-off time.
pub const PRUNE_AUTHENTICATION_CAUSES: &str = "DELETE FROM authentication_causes \
WHERE session_id IN (SELECT id FROM browser_sessions \
WHERE expires_at < ?1 OR retired_at < ?1)";

/// Housekeeping: deletes sessions that expired or were retired before `?1`.
/// They can no longer sign anyone in.
pub const PRUNE_BROWSER_SESSIONS: &str =
    "DELETE FROM browser_sessions WHERE expires_at < ?1 OR retired_at < ?1";

/// Who causes one sign-in email, for the send limits of the issue batch.
/// Make the digests with [`crate::ChallengeKeys::limit_subject`], with the
/// kinds `address`, `client` and `network`. The principal's digest is made by
/// [`crate::issue`] itself, so the code cap holds per principal however the
/// host normalizes the address.
pub struct SendSubject<'a> {
    /// The limits to apply.
    pub limits: SendLimits,
    /// The keyed digest of the normalized email address.
    pub address_digest: &'a [u8; 32],
    /// The keyed digest of the client (for example an IP address or prefix).
    pub client_digest: &'a [u8; 32],
    /// The keyed digest of the network of the client, with the kind
    /// `network`: for example the text of `rate_limit::NetworkKey` (an IPv6
    /// /48, or the IPv4 address). All clients of one network share the
    /// limit [`SendLimits::network_per_day`].
    pub network_digest: &'a [u8; 32],
}

/// [`RECORD_SEND`] with its parameters; [`super::issue`] puts it first.
pub(crate) fn record_send<'a>(
    record: &'a ChallengeRecord,
    send: &SendSubject<'a>,
) -> Statement<'a> {
    let limits = send.limits;
    let limit = |value: u32| Value::Integer(i64::from(value));
    let rationed = limits.code_policy() == crate::CodePolicy::Rationed;
    let code = |value: u32| limit(if rationed { value } else { 0 });
    Statement::new(
        RECORD_SEND,
        vec![
            Value::Text(record.app()),
            Value::Blob(send.address_digest),
            Value::Blob(send.client_digest),
            Value::Integer(record.issued_at()),
            Value::Text(record.identifier()),
            Value::Blob(&record.principal_digest),
            limit(limits.address_client_per_hour()),
            limit(limits.address_client_per_day()),
            limit(limits.client_per_hour()),
            limit(limits.client_per_day()),
            code(limits.code_mails_per_day()),
            limit(limits.mails_per_address_per_day()),
            code(limits.app_code_mails_per_hour()),
            Value::Blob(send.network_digest),
            limit(limits.network_per_day()),
        ],
    )
}

/// The four housekeeping statements, in this order, as one D1 `batch` (or
/// one transaction); run them now and then (for example from a cron
/// trigger): [`PRUNE_CHALLENGES`], [`PRUNE_SENDS`],
/// [`PRUNE_AUTHENTICATION_CAUSES`], [`PRUNE_BROWSER_SESSIONS`]. Rows that
/// ended more than one day before `now` go. `now` is Unix seconds; a value
/// in milliseconds would delete live rows, so it is refused.
pub fn prune(now: i64) -> Result<[Statement<'static>; 4], Error> {
    crate::issue::validate_now(now)?;
    let before = Value::Integer(now - DAY);
    Ok([
        Statement::new(PRUNE_CHALLENGES, vec![before]),
        Statement::new(PRUNE_SENDS, vec![before]),
        Statement::new(PRUNE_AUTHENTICATION_CAUSES, vec![before]),
        Statement::new(PRUNE_BROWSER_SESSIONS, vec![before]),
    ])
}
