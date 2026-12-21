//! The fresh subscription state: built only from Stripe's answer to a
//! request that the host sent itself.

use crate::fact::parse_fact;
use crate::fields::prefixed_id;
use crate::{CustomerBinding, Error, PendingLookup, SubscriptionFact, VERSION};
use serde_json::Value;
use stripe_protocol::{Ownership, Request};

/// The subscription as Stripe returns it now, for the decision after an
/// event, with the binding that was read before the fetch. It has no
/// public constructor: only [`parse_subscription_from_own_stripe_call`]
/// makes one, so code cannot stand an event's own (possibly stale)
/// snapshot in for it by mistake, nor pair it with a revision read later.
/// The type cannot prove where the parsed bytes came from (see that
/// function).
///
/// ```compile_fail,E0451
/// let fresh = subscription_payments::FetchedSubscription { fact: todo!(), binding: todo!() };
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedSubscription {
    fact: SubscriptionFact,
    binding: CustomerBinding,
}

impl FetchedSubscription {
    /// The subscription fact.
    pub fn fact(&self) -> &SubscriptionFact {
        &self.fact
    }

    /// The binding of the request whose answer this is.
    pub fn binding(&self) -> &CustomerBinding {
        &self.binding
    }
}

/// Reads Stripe's answer to `pending` (from
/// [`crate::subscription_lookup_request`]): its HTTP `status` and its body
/// `raw`. The subscription must be the one the request names and carry
/// this application's marker. A status other than 2xx, or a body that is
/// not a subscription object (Stripe's error JSON), is
/// [`Error::ProviderAnswer`]: retry later.
///
/// **What this proves, and what it cannot.** It proves that `raw` is a
/// well-formed subscription of this application with the id the request
/// names. It cannot prove that the bytes are Stripe's answer, nor that
/// they are fresh: the event's own `data.object` passes every check, and
/// storing it brings back the stale-snapshot problem (finding M3). Pass
/// only the body that the host's own HTTPS client received from
/// `api.stripe.com` for `pending.request()`.
pub fn parse_subscription_from_own_stripe_call(
    status: u16,
    raw: &[u8],
    pending: &PendingLookup,
    ownership: Ownership<'_>,
) -> Result<FetchedSubscription, Error> {
    let fact = read_answer(status, raw, pending, ownership)??;
    Ok(FetchedSubscription {
        fact,
        binding: pending.binding().clone(),
    })
}

/// The answer to `pending`: the outer error when the answer is not a
/// subscription object of the pinned version (an error status or body of
/// Stripe, the transport or the host is wrong; retry later), the inner one
/// when Stripe's subscription cannot be used (its shape, its marker or its
/// id). Only a 2xx subscription object can be inner (finding F1).
pub(crate) fn read_answer(
    status: u16,
    raw: &[u8],
    pending: &PendingLookup,
    ownership: Ownership<'_>,
) -> Result<Result<SubscriptionFact, Error>, Error> {
    ownership.validate().map_err(|_| Error::InvalidInput)?;
    if !(200..300).contains(&status) {
        return Err(Error::ProviderAnswer);
    }
    let value = body(raw, pending.request())?;
    if value.get("object").and_then(Value::as_str) != Some("subscription") {
        return Err(Error::ProviderAnswer);
    }
    if !crate::event::is_owned(&value, ownership) {
        return Ok(Err(Error::InvalidProviderFact));
    }
    Ok(parse_fact(&value).and_then(|fact| {
        if fact.subscription_id() == pending.binding().subscription_id() {
            Ok(fact)
        } else {
            Err(Error::InvalidProviderFact)
        }
    }))
}

/// `GET /v1/subscriptions?customer=..&status=all&limit=100`, one page of a
/// customer's history; `starting_after` is the last id of the page before.
pub fn subscription_list_request(
    customer_id: &str,
    starting_after: Option<&str>,
) -> Result<Request, Error> {
    if !prefixed_id(customer_id, "cus_")
        || starting_after.is_some_and(|id| !prefixed_id(id, "sub_"))
    {
        return Err(Error::InvalidInput);
    }
    let mut path = format!("/v1/subscriptions?customer={customer_id}&status=all&limit=100");
    if let Some(id) = starting_after {
        path.push_str("&starting_after=");
        path.push_str(id);
    }
    Ok(get(path))
}

/// One page of a customer's subscriptions, from [`parse_subscription_page_from_own_stripe_call`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionPage {
    pub(crate) items: Vec<SubscriptionFact>,
    pub(crate) has_more: bool,
}

impl SubscriptionPage {
    /// The subscriptions of the page.
    pub fn items(&self) -> &[SubscriptionFact] {
        &self.items
    }

    /// True when another page follows.
    pub fn has_more(&self) -> bool {
        self.has_more
    }
}

/// Reads Stripe's answer to a [`subscription_list_request`]. Every item
/// must belong to the customer of the request. As for
/// [`parse_subscription_from_own_stripe_call`], pass only the body that the
/// host's own HTTPS call to Stripe received; the parser cannot check that.
pub fn parse_subscription_page_from_own_stripe_call(
    raw: &[u8],
    request: &Request,
) -> Result<SubscriptionPage, Error> {
    let customer = request
        .path
        .strip_prefix("/v1/subscriptions?customer=")
        .and_then(|rest| rest.split('&').next())
        .filter(|_| request.method == "GET")
        .ok_or(Error::InvalidInput)?;
    let value = body(raw, request)?;
    if value.get("object").and_then(Value::as_str) != Some("list") {
        return Err(Error::InvalidProviderFact);
    }
    let items = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or(Error::InvalidProviderFact)?
        .iter()
        .map(parse_fact)
        .collect::<Result<Vec<_>, _>>()?;
    if items.iter().any(|item| item.customer_id() != customer) {
        return Err(Error::InvalidProviderFact);
    }
    let has_more = value
        .get("has_more")
        .and_then(Value::as_bool)
        .ok_or(Error::InvalidProviderFact)?;
    Ok(SubscriptionPage { items, has_more })
}

fn get(path: String) -> Request {
    Request {
        method: "GET",
        path,
        body: String::new(),
        idempotency_key: None,
        version: VERSION,
    }
}

fn body(raw: &[u8], request: &Request) -> Result<Value, Error> {
    if request.version != VERSION {
        return Err(Error::InvalidVersion);
    }
    if raw.len() > stripe_protocol::MAX_BODY_BYTES {
        return Err(Error::InvalidProviderFact);
    }
    serde_json::from_slice(raw).map_err(|_| Error::InvalidProviderFact)
}
