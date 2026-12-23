//! The subscribe statement, and the reader of its result.

use super::{Statement, Value};
use crate::keys::{ConfirmToken, NewsletterKeys};
use crate::{Error, Subscription, check_time};

/// At most one confirmation email for one inbox of a list in this time.
pub const BETWEEN_SENDS_SECONDS: i64 = 600;
/// At most this many confirmation emails for one inbox of a list in 24
/// hours.
pub const SENDS_PER_DAY: u32 = 3;
/// After an unsubscribe: at most one confirmation email in this time (7
/// days), counted only from the emails that went out after the unsubscribe.
/// The first email after an unsubscribe has only the limits above, so a
/// person who unsubscribed by mistake can come back at once.
pub const UNSUBSCRIBED_BETWEEN_SENDS_SECONDS: i64 = 7 * 86_400;

/// Subscribes one inbox, in ONE statement. It inserts a `pending` row, or
/// it updates a `pending` or `unsubscribed` row with the typed address, a
/// new token, the name and the source; the state stays as it is (an
/// unsubscribed row becomes `confirmed` only at the confirm). It writes
/// only while no confirmation email went to this inbox of this list in the
/// last 10 minutes and fewer than 3 in the last 24 hours, and, for an
/// unsubscribed row, none in the last 7 days after the unsubscribe. The row
/// is found by its mailbox, so every alias of one inbox shares the limits.
/// A `confirmed` row, and a refused repeat, are not written at all: the
/// name, the token and the times stay, and the earlier link stays valid.
/// Two requests at the same time give one row.
///
/// `?1` list, `?2` address, `?3` mailbox, `?4` name or `NULL`, `?5`
/// source, `?6` token digest, `?7` now (Unix seconds). Returns `id`: one
/// row when the confirmation email must go out, no row when nothing
/// changed.
pub const SUBSCRIBE: &str = "INSERT INTO newsletter_subscribers \
(list, address, mailbox, name, state, source, token_digest, token_at, sent_at_1, created_at) \
VALUES (?1, ?2, ?3, ?4, 'pending', ?5, ?6, ?7, ?7, ?7) \
ON CONFLICT (list, mailbox) DO UPDATE SET \
address = excluded.address, name = excluded.name, source = excluded.source, \
token_digest = excluded.token_digest, token_at = excluded.token_at, \
sent_at_3 = sent_at_2, sent_at_2 = sent_at_1, sent_at_1 = excluded.sent_at_1 \
WHERE state <> 'confirmed' AND sent_at_1 <= excluded.sent_at_1 - 600 \
AND (sent_at_3 IS NULL OR sent_at_3 <= excluded.sent_at_1 - 86400) \
AND (state = 'pending' OR sent_at_1 < unsubscribed_at \
OR sent_at_1 <= excluded.sent_at_1 - 604800) \
RETURNING id";

/// One subscribe: the statement, and the new token that only
/// [`Self::decide`] gives out. Deliberately without `Debug` and `Clone`.
pub struct Subscribe<'a> {
    subscription: &'a Subscription,
    token: ConfirmToken,
    digest: [u8; 32],
    now: i64,
}

/// The subscribe of `subscription` at `now`, with a new confirmation token
/// of 256 random bits. Only its keyed digest goes into the statement.
///
/// # Errors
///
/// [`Error::InvalidTime`] when `now` is not Unix seconds; [`Error::Random`]
/// when the random generator fails.
pub fn subscribe<'a>(
    keys: &NewsletterKeys,
    subscription: &'a Subscription,
    now: i64,
) -> Result<Subscribe<'a>, Error> {
    check_time(now)?;
    let token = ConfirmToken::generate()?;
    let digest = keys.confirm_digest(&subscription.list, &token.bytes);
    Ok(Subscribe {
        subscription,
        token,
        digest,
        now,
    })
}

impl<'a> Subscribe<'a> {
    /// [`SUBSCRIBE`] with its parameters. Run it as ONE statement (or alone
    /// in one transaction), never twice for one decision.
    pub fn statement(&self) -> Statement<'_> {
        let s = self.subscription;
        Statement::new(
            SUBSCRIBE,
            vec![
                Value::Text(&s.list),
                Value::Text(&s.address),
                Value::Text(&s.mailbox),
                s.name.as_deref().map_or(Value::Null, Value::Text),
                Value::Text(&s.source),
                Value::Blob(&self.digest),
                Value::Integer(self.now),
            ],
        )
    }

    /// The decision from the number of rows that [`Self::statement`]
    /// returned, or `Err(())` when it failed.
    ///
    /// | Rows | Decision |
    /// | --- | --- |
    /// | 1 | [`SubscribeDecision::SendConfirmation`] with the token |
    /// | 0 | [`SubscribeDecision::NothingToSend`] |
    /// | anything else, or `Err` | [`SubscribeDecision::Unavailable`] |
    ///
    /// It takes `self`, so the token leaves only with a stored row.
    pub fn decide(self, rows: Result<usize, ()>) -> SubscribeDecision {
        match rows {
            Ok(1) => SubscribeDecision::SendConfirmation(self.token),
            Ok(0) => SubscribeDecision::NothingToSend,
            Ok(_) | Err(()) => SubscribeDecision::Unavailable,
        }
    }
}

/// What the subscribe decided. Deliberately without `Debug`: it can hold
/// the token.
pub enum SubscribeDecision {
    /// The row holds the digest of this token: show
    /// [`crate::SUBSCRIBE_ANSWER`] first, then send the confirmation email
    /// with it ([`crate::confirmation_email`]) after the answer
    /// (`ctx.wait_until` on a Worker), so this case answers after the same
    /// work as [`Self::NothingToSend`].
    SendConfirmation(ConfirmToken),
    /// Nothing changed (the inbox is confirmed, or a confirmation email
    /// went out a short time ago): send nothing, and show
    /// [`crate::SUBSCRIBE_ANSWER`], the same text.
    NothingToSend,
    /// The storage failed (an error, a migration that did not run, an
    /// unexpected result): send nothing, and show "We could not save your
    /// request. Try again later." Never say that an email was sent.
    Unavailable,
}
