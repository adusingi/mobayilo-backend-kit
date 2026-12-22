//! The record batch (one send per stamp and the daily limits), its
//! decision, and the prune.

use super::{Statement, Value};
use crate::{Accepted, Error, FormKeys, check_time};

/// The highest daily limit.
pub const MAX_DAILY_LIMIT: u32 = 1_000_000;

/// Statement 1 of the record batch: stores one send, only while the stamp
/// is new **and** no daily limit is reached. A known stamp stops at the
/// first test, so it runs none of the three counts, and nothing is written.
///
/// `?1` form name, `?2` stamp digest, `?3` client digest, `?4` network
/// digest, `?5` now (Unix seconds), `?6` to `?8` the limits of the client,
/// the network and the form in the last 24 hours. One row (`sent_at`): a
/// new send. `ON CONFLICT DO NOTHING` covers a second send of the same stamp
/// that runs at the same time.
pub const RECORD_SEND: &str = "INSERT INTO form_sends \
(form, stamp_digest, client_digest, network_digest, sent_at) \
SELECT ?1, ?2, ?3, ?4, ?5 \
WHERE NOT EXISTS (SELECT 1 FROM form_sends WHERE stamp_digest = ?2) \
AND (SELECT count(*) FROM form_sends WHERE client_digest = ?3 AND sent_at > ?5 - 86400) < ?6 \
AND (SELECT count(*) FROM form_sends WHERE network_digest = ?4 AND sent_at > ?5 - 86400) < ?7 \
AND (SELECT count(*) FROM form_sends WHERE form = ?1 AND sent_at > ?5 - 86400) < ?8 \
ON CONFLICT (stamp_digest) DO NOTHING \
RETURNING sent_at";

/// Statement 2 of the record batch: whether the stamp is stored, after
/// statement 1. `?1` stamp digest. One row: stored (now or before).
pub const FIND_STAMP: &str = "SELECT 1 AS stored FROM form_sends WHERE stamp_digest = ?1";

/// Deletes the rows before `?1`: they no longer count, and their stamps
/// are too old to come back under any `StampPolicy`.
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

/// The record of one accepted send: two statements for ONE D1 `batch`
/// (one transaction on SQLite), and the reader of their results.
/// Deliberately without `Debug` and `Clone`: it holds keyed digests.
pub struct Record {
    statements: [Statement; 2],
}

impl Record {
    /// The statements, in order: [`RECORD_SEND`], then [`FIND_STAMP`]. Run
    /// them as ONE batch, never one by one.
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }

    /// The decision from the number of rows of **each** statement of the
    /// batch, in order, or `Err(())` when the batch failed.
    ///
    /// | Rows | Decision |
    /// | --- | --- |
    /// | `[1, 1]` | [`SendDecision::Send`] |
    /// | `[0, 1]` | [`SendDecision::AlreadySent`] |
    /// | `[0, 0]` | [`SendDecision::LimitReached`] |
    /// | anything else, or `Err` | [`SendDecision::Unavailable`] |
    ///
    /// A list with another length (for example only the rows of the last
    /// statement) or in another order is `Unavailable`: nothing is sent.
    pub fn decide(&self, rows: Result<&[usize], ()>) -> SendDecision {
        match rows {
            Ok([1, 1]) => SendDecision::Send,
            Ok([0, 1]) => SendDecision::AlreadySent,
            Ok([0, 0]) => SendDecision::LimitReached,
            Ok(_) | Err(()) => SendDecision::Unavailable,
        }
    }
}

/// The record batch for `accepted`, sent by `client` in `network` at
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
    let stamp = keys.digest(form, "stamp", accepted.nonce());
    let insert = vec![
        Value::Text(form),
        Value::Blob(stamp),
        Value::Blob(keys.digest(form, "client", client.as_bytes())),
        Value::Blob(keys.digest(form, "network", network.as_bytes())),
        Value::Integer(now),
        Value::Integer(i64::from(limits.client)),
        Value::Integer(i64::from(limits.network)),
        Value::Integer(i64::from(limits.form)),
    ];
    Ok(Record {
        statements: [
            Statement::new(RECORD_SEND, insert),
            Statement::new(FIND_STAMP, vec![Value::Blob(stamp)]),
        ],
    })
}

/// What the record batch decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendDecision {
    /// Counted: send the message now.
    Send,
    /// This stamp was already sent (a double click, the back button, a
    /// replay): send nothing. The page says that the form was already sent.
    AlreadySent,
    /// A daily limit (of the client, of its network, or of the form) is
    /// reached: send nothing. The batch does not say which one, so the page
    /// says only that the site has too many messages today.
    LimitReached,
    /// The storage failed (an error, a migration that did not run, an
    /// unexpected result): send nothing. It fails closed: no mail without
    /// a count.
    Unavailable,
}

/// The time before which [`prune`] deletes rows: 7 days
/// ([`crate::MAX_AGE_LIMIT_SECONDS`]), the longest stamp age of any
/// policy, so a used stamp cannot come back after its row is gone, also
/// after a deploy that makes the age longer.
pub const PRUNE_KEEP_SECONDS: i64 = crate::MAX_AGE_LIMIT_SECONDS as i64;

/// [`PRUNE_SENDS`] at `now`: deletes the rows older than
/// [`PRUNE_KEEP_SECONDS`].
///
/// # Errors
///
/// [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn prune(now: i64) -> Result<Statement, Error> {
    check_time(now)?;
    Ok(Statement::new(
        PRUNE_SENDS,
        vec![Value::Integer(now.saturating_sub(PRUNE_KEEP_SECONDS))],
    ))
}
