//! The record statement (one send per stamp and the daily limits), its
//! decision, and the prune.

use super::{Statement, Value};
use crate::{Accepted, Error, FormKeys, StampPolicy, check_time};

/// The length of the window of the daily limits, in seconds.
const DAY: i64 = 86_400;

/// The highest daily limit.
pub const MAX_DAILY_LIMIT: u32 = 1_000_000;

/// Records one send, only while the stamp is new and no daily limit is
/// reached; when the stamp is already stored, it adds one to its
/// `replays` and stores nothing new.
///
/// `?1` form name, `?2` stamp digest, `?3` client digest, `?4` network
/// digest, `?5` now (Unix seconds), `?6` to `?8` the limits of the client,
/// the network and the form in the last 24 hours.
///
/// The rows: one row with `replays = 0` is a new send; one row with
/// `replays > 0` is a second send of the stamp; no row is a reached limit.
/// The `WHERE` lets a known stamp through to the conflict, so a second send
/// is told apart also when a limit is reached.
pub const RECORD_SEND: &str = "INSERT INTO form_sends \
(form, stamp_digest, client_digest, network_digest, sent_at) \
SELECT ?1, ?2, ?3, ?4, ?5 \
WHERE EXISTS (SELECT 1 FROM form_sends WHERE stamp_digest = ?2) \
OR ((SELECT count(*) FROM form_sends WHERE client_digest = ?3 AND sent_at > ?5 - 86400) < ?6 \
AND (SELECT count(*) FROM form_sends WHERE network_digest = ?4 AND sent_at > ?5 - 86400) < ?7 \
AND (SELECT count(*) FROM form_sends WHERE form = ?1 AND sent_at > ?5 - 86400) < ?8) \
ON CONFLICT (stamp_digest) DO UPDATE SET replays = replays + 1 \
RETURNING replays";

/// Deletes the rows before `?1`: they no longer count, and their stamps
/// are too old to come back.
pub const PRUNE_SENDS: &str = "DELETE FROM form_sends WHERE sent_at < ?1";

/// The daily limits of one form: sends in the last 24 hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DailyLimits {
    client: u32,
    network: u32,
    form: u32,
}

impl DailyLimits {
    /// 10 for one client, 30 for one network, 200 for the form.
    pub const DEFAULT: Self = Self {
        client: 10,
        network: 30,
        form: 200,
    };

    /// Other limits.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidPolicy`] unless each limit is 1 to
    /// [`MAX_DAILY_LIMIT`].
    pub const fn new(client: u32, network: u32, form: u32) -> Result<Self, Error> {
        if !limit_ok(client) || !limit_ok(network) || !limit_ok(form) {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self {
            client,
            network,
            form,
        })
    }
}

const fn limit_ok(limit: u32) -> bool {
    limit >= 1 && limit <= MAX_DAILY_LIMIT
}

impl Default for DailyLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The record statement of one accepted send. Deliberately without
/// `Debug`: it holds keyed digests.
pub struct Record {
    statement: Statement,
}

impl Record {
    /// The statement to run, as one unit.
    pub fn statement(&self) -> &Statement {
        &self.statement
    }
}

/// [`RECORD_SEND`] for `accepted`, sent by `client` in `network` at
/// `now`. Pass the text of `ClientKey` and `NetworkKey` of `rate-limit`
/// (or any stable key of the client and of its network); only their keyed
/// digests, bound to the form, are stored.
///
/// # Errors
///
/// [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn record(
    keys: &FormKeys,
    accepted: &Accepted,
    client: &str,
    network: &str,
    limits: DailyLimits,
    now: i64,
) -> Result<Record, Error> {
    check_time(now)?;
    let form = accepted.form().name();
    let params = vec![
        Value::Text(form),
        Value::Blob(keys.digest(form, "stamp", accepted.nonce())),
        Value::Blob(keys.digest(form, "client", client.as_bytes())),
        Value::Blob(keys.digest(form, "network", network.as_bytes())),
        Value::Integer(now),
        Value::Integer(i64::from(limits.client)),
        Value::Integer(i64::from(limits.network)),
        Value::Integer(i64::from(limits.form)),
    ];
    Ok(Record {
        statement: Statement::new(RECORD_SEND, params),
    })
}

/// What the record statement decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendDecision {
    /// Counted: send the message now.
    Send,
    /// This stamp was already sent (a double click, the back button, a
    /// replay): send nothing. The page says that the message was already
    /// sent.
    AlreadySent,
    /// A daily limit is reached: send nothing. The page says that nothing
    /// was sent, and when to try again (tomorrow).
    LimitReached,
    /// The storage failed (an error, a migration that did not run, an
    /// unexpected result): send nothing. It fails closed: no mail without
    /// a count.
    Unavailable,
}

/// The decision from the `replays` column of the rows that the record
/// statement returned, or `Err(())` when the statement failed.
pub fn decide(rows: Result<&[i64], ()>) -> SendDecision {
    match rows {
        Ok([]) => SendDecision::LimitReached,
        Ok([0]) => SendDecision::Send,
        Ok([replays]) if *replays > 0 => SendDecision::AlreadySent,
        Ok(_) | Err(()) => SendDecision::Unavailable,
    }
}

/// [`PRUNE_SENDS`] at `now`: deletes the rows older than 24 hours or than
/// the longest stamp age of `policy`, whichever is longer, so a stamp that
/// can still come back keeps its row.
///
/// # Errors
///
/// [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn prune(now: i64, policy: StampPolicy) -> Result<Statement, Error> {
    check_time(now)?;
    let keep = DAY.max(i64::from(policy.max_age_seconds()));
    Ok(Statement::new(
        PRUNE_SENDS,
        vec![Value::Integer(now.saturating_sub(keep))],
    ))
}
