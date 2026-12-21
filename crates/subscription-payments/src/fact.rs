//! Subscription facts: parsing and validation under the Dahlia schema.

use crate::fields::{id, number, optional_time, prefixed_id, provider_id, string, valid_time};
use crate::{Error, VERSION};
use serde_json::Value;
use stripe_protocol::SupportedVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Stripe subscription status.
pub enum Status {
    /// `active`.
    Active,
    /// `trialing`.
    Trialing,
    /// `past_due`.
    PastDue,
    /// `unpaid`.
    Unpaid,
    /// `incomplete`.
    Incomplete,
    /// `incomplete_expired` (terminal).
    IncompleteExpired,
    /// `paused`.
    Paused,
    /// `canceled` (terminal).
    Canceled,
}

impl Status {
    /// The Stripe status string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Trialing => "trialing",
            Self::PastDue => "past_due",
            Self::Unpaid => "unpaid",
            Self::Incomplete => "incomplete",
            Self::IncompleteExpired => "incomplete_expired",
            Self::Paused => "paused",
            Self::Canceled => "canceled",
        }
    }

    /// True for `incomplete_expired` and `canceled`: the subscription cannot
    /// become active again.
    pub const fn terminal(self) -> bool {
        matches!(self, Self::IncompleteExpired | Self::Canceled)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A validated subscription with one monthly price and quantity one.
pub struct SubscriptionFact {
    /// The subscription id (`sub_...`).
    pub subscription_id: String,
    /// The customer id (`cus_...`).
    pub customer_id: String,
    /// The host's user id from `metadata[user_id]`.
    pub user_id: String,
    /// The price id (`price_...`) of the only item.
    pub price_id: String,
    /// Item quantity; always 1.
    pub quantity: i64,
    /// True for live mode.
    pub livemode: bool,
    /// Creation time in Unix seconds; orders replacement subscriptions.
    pub created: i64,
    /// The status.
    pub status: Status,
    /// Trial start, if the subscription had a trial.
    pub trial_start: Option<i64>,
    /// Trial end, if the subscription had a trial.
    pub trial_end: Option<i64>,
    /// End of the current billing period, from the subscription item.
    pub current_period_end: i64,
    /// True when the subscription ends at the period end.
    pub cancel_at_period_end: bool,
}

impl SubscriptionFact {
    /// True when the subscription had a trial; the customer gets no second one.
    pub fn used_trial(&self) -> bool {
        self.trial_start.is_some() || self.trial_end.is_some()
    }
}

#[derive(Clone, Copy, Debug)]
/// The values a parsed subscription must have; any difference is an error.
pub struct ExpectedSubscription<'a> {
    /// The expected customer id.
    pub customer_id: &'a str,
    /// The expected `metadata[user_id]`.
    pub user_id: &'a str,
    /// The expected price id.
    pub price_id: &'a str,
    /// The expected mode.
    pub livemode: bool,
}

/// Parses one authenticated provider lookup under the deliberate Dahlia schema.
/// Transport authentication remains host-owned.
pub fn parse_authenticated_subscription(
    raw: &[u8],
    version: SupportedVersion,
    expected: ExpectedSubscription<'_>,
) -> Result<SubscriptionFact, Error> {
    if version != VERSION {
        return Err(Error::InvalidVersion);
    }
    if raw.len() > stripe_protocol::MAX_BODY_BYTES {
        return Err(Error::InvalidProviderFact);
    }
    let value: Value = serde_json::from_slice(raw).map_err(|_| Error::InvalidProviderFact)?;
    parse_fact(&value, expected)
}

pub(crate) fn parse_fact(
    value: &Value,
    expected: ExpectedSubscription<'_>,
) -> Result<SubscriptionFact, Error> {
    if string(value, "object")? != "subscription" {
        return Err(Error::InvalidProviderFact);
    }
    let status = match string(value, "status")? {
        "active" => Status::Active,
        "trialing" => Status::Trialing,
        "past_due" => Status::PastDue,
        "unpaid" => Status::Unpaid,
        "incomplete" => Status::Incomplete,
        "incomplete_expired" => Status::IncompleteExpired,
        "paused" => Status::Paused,
        "canceled" => Status::Canceled,
        _ => return Err(Error::InvalidProviderFact),
    };
    let items = value
        .get("items")
        .and_then(|items| items.get("data"))
        .and_then(Value::as_array)
        .ok_or(Error::InvalidProviderFact)?;
    if items.len() != 1 {
        return Err(Error::InvalidProviderFact);
    }
    let item = &items[0];
    let fact = SubscriptionFact {
        subscription_id: id(value, "id", "sub_")?,
        customer_id: id(value, "customer", "cus_")?,
        user_id: value
            .get("metadata")
            .and_then(|metadata| metadata.get("user_id"))
            .and_then(Value::as_str)
            .filter(|value| provider_id(value))
            .ok_or(Error::InvalidProviderFact)?
            .into(),
        price_id: item
            .get("price")
            .and_then(|price| price.get("id"))
            .and_then(Value::as_str)
            .filter(|value| prefixed_id(value, "price_"))
            .ok_or(Error::InvalidProviderFact)?
            .into(),
        quantity: number(item, "quantity")?,
        livemode: value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or(Error::InvalidProviderFact)?,
        created: number(value, "created")?,
        status,
        trial_start: optional_time(value.get("trial_start"))?,
        trial_end: optional_time(value.get("trial_end"))?,
        current_period_end: number(item, "current_period_end")?,
        cancel_at_period_end: value
            .get("cancel_at_period_end")
            .and_then(Value::as_bool)
            .ok_or(Error::InvalidProviderFact)?,
    };
    validate_fact(&fact)?;
    if fact.customer_id != expected.customer_id
        || fact.user_id != expected.user_id
        || fact.price_id != expected.price_id
        || fact.livemode != expected.livemode
    {
        return Err(Error::InvalidProviderFact);
    }
    Ok(fact)
}

pub(crate) fn validate_fact(fact: &SubscriptionFact) -> Result<(), Error> {
    if !prefixed_id(&fact.subscription_id, "sub_")
        || !prefixed_id(&fact.customer_id, "cus_")
        || !provider_id(&fact.user_id)
        || !prefixed_id(&fact.price_id, "price_")
        || fact.quantity != 1
        || !valid_time(fact.created)
        || !valid_time(fact.current_period_end)
        || fact.trial_start.is_some_and(|value| !valid_time(value))
        || fact.trial_end.is_some_and(|value| !valid_time(value))
    {
        return Err(Error::InvalidProviderFact);
    }
    Ok(())
}
