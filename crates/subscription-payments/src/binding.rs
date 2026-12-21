//! The host's customer row and the subscription's `revision`, read in ONE
//! statement before the fetch, and the lookup request made from it
//! (finding P-L1).
//!
//! The safe order is the only order the types allow: a
//! [`CustomerBinding`] comes only from the row of [`sql::select_customer`],
//! the lookup request ([`PendingLookup`]) only from a binding, and the
//! revision travels inside the request and the fetched state to the
//! upsert. A host cannot send the fetch before it read the revision, nor
//! pass a revision of its own choosing.

use crate::fields::{prefixed_id, provider_id};
use crate::sql::{SELECT_CUSTOMER, Statement, Value};
use crate::{Error, VERSION};
use stripe_protocol::Request;
use stripe_protocol::sql::MAX_SAFE_INTEGER;

/// [`SELECT_CUSTOMER`] for one customer and one subscription, and the only
/// reader of its row. Made by [`crate::sql::select_customer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomerQuery {
    customer_id: String,
    subscription_id: String,
    statement: Statement,
}

impl CustomerQuery {
    pub(crate) fn new(customer_id: &str, subscription_id: &str) -> Result<Self, Error> {
        if !prefixed_id(customer_id, "cus_") || !prefixed_id(subscription_id, "sub_") {
            return Err(Error::InvalidInput);
        }
        let statement = Statement::new(
            SELECT_CUSTOMER,
            vec![customer_id.into(), subscription_id.into()],
        );
        Ok(Self {
            customer_id: customer_id.into(),
            subscription_id: subscription_id.into(),
            statement,
        })
    }

    /// The statement to run, as one unit, BEFORE the fetch.
    pub fn statement(&self) -> &Statement {
        &self.statement
    }

    /// Reads the row that [`Self::statement`] returned. `column` gives the
    /// value of a named column of that row (`None` when it has none). No
    /// row means the customer is not this host's: do not fetch, answer
    /// 2xx ([`crate::LifecycleIgnore::UnknownCustomer`]).
    ///
    /// The row must name this query's customer and subscription, and its
    /// `revision` must be a count (0 to 2^53 - 1); otherwise the answer is
    /// [`Error::InvalidInput`].
    pub fn binding(
        self,
        mut column: impl FnMut(&str) -> Option<Value>,
    ) -> Result<CustomerBinding, Error> {
        let text = |value: Option<Value>| match value {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        };
        let integer = |value: Option<Value>| match value {
            Some(Value::Integer(number)) => Some(number),
            _ => None,
        };
        let same_customer = text(column("customer_id")).as_deref() == Some(&*self.customer_id);
        let same_subscription =
            text(column("subscription_id")).as_deref() == Some(&*self.subscription_id);
        let user_id = text(column("user_id")).filter(|user| provider_id(user));
        let livemode = integer(column("livemode")).filter(|flag| matches!(flag, 0 | 1));
        let revision =
            integer(column("revision")).filter(|count| (0..=MAX_SAFE_INTEGER).contains(count));
        match (
            same_customer && same_subscription,
            user_id,
            livemode,
            revision,
        ) {
            (true, Some(user_id), Some(livemode), Some(revision)) => Ok(CustomerBinding {
                customer_id: self.customer_id,
                subscription_id: self.subscription_id,
                user_id,
                livemode: livemode == 1,
                revision,
            }),
            _ => Err(Error::InvalidInput),
        }
    }
}

/// The host's own customer row and the subscription's `revision`, as one
/// statement read them BEFORE the fetch. Only
/// [`CustomerQuery::binding`] makes one; the revision cannot be set or read
/// by the host.
///
/// ```compile_fail,E0451
/// let binding = subscription_payments::CustomerBinding {
///     customer_id: "cus_1".into(),
///     subscription_id: "sub_1".into(),
///     user_id: "user_1".into(),
///     livemode: false,
///     revision: 0,
/// };
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomerBinding {
    customer_id: String,
    subscription_id: String,
    user_id: String,
    livemode: bool,
    revision: i64,
}

impl CustomerBinding {
    /// The customer (`cus_...`).
    pub fn customer_id(&self) -> &str {
        &self.customer_id
    }

    /// The subscription (`sub_...`) whose revision was read.
    pub fn subscription_id(&self) -> &str {
        &self.subscription_id
    }

    /// The host's user of that customer.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    /// The mode the customer was created in.
    pub fn livemode(&self) -> bool {
        self.livemode
    }

    pub(crate) fn revision(&self) -> i64 {
        self.revision
    }
}

/// `GET /v1/subscriptions/{id}` for the subscription of a binding, read
/// before this request exists. Send [`Self::request`] with the secret key;
/// its answer goes to [`crate::parse_subscription_from_own_stripe_call`]
/// (after an event) or [`crate::decide_refresh`] (without one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingLookup {
    binding: CustomerBinding,
    request: Request,
}

impl PendingLookup {
    /// The request to send.
    pub fn request(&self) -> &Request {
        &self.request
    }

    /// The binding the request was made from.
    pub fn binding(&self) -> &CustomerBinding {
        &self.binding
    }
}

/// The lookup of the binding's subscription. It takes the binding, so the
/// revision is always read before the fetch is sent (finding P-L1).
///
/// ```compile_fail,E0308
/// let request = subscription_payments::subscription_lookup_request("sub_1");
/// ```
pub fn subscription_lookup_request(binding: CustomerBinding) -> PendingLookup {
    let request = Request {
        method: "GET",
        path: format!("/v1/subscriptions/{}", binding.subscription_id),
        body: String::new(),
        idempotency_key: None,
        version: VERSION,
    };
    PendingLookup { binding, request }
}
