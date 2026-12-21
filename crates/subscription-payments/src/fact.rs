//! Subscription facts: parsing and validation under the Dahlia schema.

use crate::Error;
use crate::fields::{id, number, optional_time, prefixed_id, provider_id, string, valid_time};
use serde_json::Value;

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

    /// The status for a Stripe status string, or `None` for one this crate
    /// does not know.
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "active" => Self::Active,
            "trialing" => Self::Trialing,
            "past_due" => Self::PastDue,
            "unpaid" => Self::Unpaid,
            "incomplete" => Self::Incomplete,
            "incomplete_expired" => Self::IncompleteExpired,
            "paused" => Self::Paused,
            "canceled" => Self::Canceled,
            _ => return None,
        })
    }

    /// True for `incomplete_expired` and `canceled`: the subscription cannot
    /// become active again.
    pub const fn terminal(self) -> bool {
        matches!(self, Self::IncompleteExpired | Self::Canceled)
    }

    /// True for the statuses that grant access without a condition:
    /// `active` and `trialing`. A `past_due` subscription grants access only
    /// inside the grace window of [`crate::PastDuePolicy`]; [`crate::access`]
    /// applies both rules and the period check.
    pub const fn grants_access(self) -> bool {
        matches!(self, Self::Active | Self::Trialing)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A validated subscription with one monthly price and quantity one. Only
/// the parsers of this crate make one; the fields are read with getters.
pub struct SubscriptionFact {
    subscription_id: String,
    customer_id: String,
    user_id: String,
    price_id: String,
    livemode: bool,
    created: i64,
    status: Status,
    trial_start: Option<i64>,
    trial_end: Option<i64>,
    current_period_start: i64,
    current_period_end: i64,
    cancel_at_period_end: bool,
}

impl SubscriptionFact {
    /// The subscription id (`sub_...`).
    pub fn subscription_id(&self) -> &str {
        &self.subscription_id
    }

    /// The customer id (`cus_...`).
    pub fn customer_id(&self) -> &str {
        &self.customer_id
    }

    /// The host's user id from `metadata[user_id]`.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    /// The price id (`price_...`) of the only item; empty for a terminal
    /// subscription without items (the stored price is then kept).
    pub fn price_id(&self) -> &str {
        &self.price_id
    }

    /// True for live mode.
    pub fn livemode(&self) -> bool {
        self.livemode
    }

    /// Creation time in Unix seconds.
    pub fn created(&self) -> i64 {
        self.created
    }

    /// The status.
    pub fn status(&self) -> Status {
        self.status
    }

    /// Start of the current billing period, from the subscription item. It
    /// only moves forward, so it orders two fetched states (R-M2). For a
    /// terminal subscription without items, both period bounds are its end
    /// (`ended_at`, else `canceled_at`, else `created`).
    pub fn current_period_start(&self) -> i64 {
        self.current_period_start
    }

    /// End of the current billing period, from the subscription item.
    pub fn current_period_end(&self) -> i64 {
        self.current_period_end
    }

    /// True when the subscription ends at the period end.
    pub fn cancel_at_period_end(&self) -> bool {
        self.cancel_at_period_end
    }

    /// True when the subscription had a trial; the user gets no second one.
    pub fn used_trial(&self) -> bool {
        self.trial_start.is_some() || self.trial_end.is_some()
    }
}

/// Reads one subscription object. A wrong type or a malformed field is
/// [`Error::InvalidProviderFact`]; a shape this crate does not support
/// (another status, several items, a quantity other than one) is
/// [`Error::Unsupported`], except for a terminal status (`canceled`,
/// `incomplete_expired`): it is read from its first item, or without one
/// when it has none, so an end of access is never dropped.
pub(crate) fn parse_fact(value: &Value) -> Result<SubscriptionFact, Error> {
    if string(value, "object")? != "subscription" {
        return Err(Error::InvalidProviderFact);
    }
    let status = Status::parse(string(value, "status")?).ok_or(Error::Unsupported)?;
    let items = value
        .get("items")
        .and_then(|items| items.get("data"))
        .and_then(Value::as_array)
        .ok_or(Error::InvalidProviderFact)?;
    // A terminal status needs no item data to be honoured (R-L3): the first
    // item is read only to fill the row, whatever the quantity or count,
    // and a terminal subscription without items is applied too.
    let item = match items.as_slice() {
        [item, ..] if status.terminal() => Some(item),
        [] if status.terminal() => None,
        [item] if number(item, "quantity")? == 1 => Some(item),
        _ => return Err(Error::Unsupported),
    };
    let (price_id, current_period_start, current_period_end) = match item {
        Some(item) => (
            item.get("price")
                .and_then(|price| price.get("id"))
                .and_then(Value::as_str)
                .filter(|value| prefixed_id(value, "price_"))
                .ok_or(Error::InvalidProviderFact)?
                .into(),
            number(item, "current_period_start")?,
            number(item, "current_period_end")?,
        ),
        None => {
            let ended = [value.get("ended_at"), value.get("canceled_at")]
                .into_iter()
                .map(optional_time)
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .flatten()
                .next();
            let end = match ended {
                Some(end) => end,
                None => number(value, "created")?,
            };
            (String::new(), end, end)
        }
    };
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
        price_id,
        livemode: value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or(Error::InvalidProviderFact)?,
        created: number(value, "created")?,
        status,
        trial_start: optional_time(value.get("trial_start"))?,
        trial_end: optional_time(value.get("trial_end"))?,
        current_period_start,
        current_period_end,
        cancel_at_period_end: value
            .get("cancel_at_period_end")
            .and_then(Value::as_bool)
            .ok_or(Error::InvalidProviderFact)?,
    };
    if !valid_time(fact.created)
        || !valid_time(fact.current_period_start)
        || !valid_time(fact.current_period_end)
        || fact.current_period_start > fact.current_period_end
    {
        return Err(Error::InvalidProviderFact);
    }
    Ok(fact)
}
