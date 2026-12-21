//! Re-checks a stored Checkout request before it is resent, and builds the
//! lookup request of a session.

use crate::checkout::{MAX_METADATA, currency, return_path};
use crate::{
    Error, Ownership, Request, ReturnOrigin, SupportedVersion, idempotency_key, identifier,
};
use std::collections::BTreeMap;

/// Everything a stored top-up request must say, from the host's own row and
/// configuration.
pub struct ExpectedCheckoutRequest<'a> {
    /// The purchase id in both metadata maps and in the idempotency key.
    pub purchase_id: &'a str,
    /// The `client_reference_id`.
    pub target_id: &'a str,
    /// The customer; `None` means the request must have no customer.
    pub customer_id: Option<&'a str>,
    /// The unit amount in minor units.
    pub amount_minor: i64,
    /// The currency.
    pub currency: &'a str,
    /// The ownership marker in both metadata maps.
    pub ownership: Ownership<'a>,
    /// The configured origin of both return URLs.
    pub origin: ReturnOrigin<'a>,
}

/// True only if `request` is exactly a request that [`crate::checkout_request`]
/// builds for `expected`: method, path, version, idempotency key, quantity
/// one, card payment, amount, currency, customer, product name, return URLs
/// on the configured origin, and identical session and payment metadata with
/// the purchase id and the ownership marker. Any other or duplicate form key
/// makes it false.
pub fn checkout_request_matches(request: &Request, expected: ExpectedCheckoutRequest<'_>) -> bool {
    let Ok(key) = idempotency_key(expected.ownership, "topup", expected.purchase_id) else {
        return false;
    };
    let Ok(origin) = expected.origin.checked() else {
        return false;
    };
    if request.method != "POST"
        || request.path != "/v1/checkout/sessions"
        || request.idempotency_key.as_deref() != Some(key.as_str())
        || request.version != SupportedVersion::Checkout2024_06_20
        || !currency(expected.currency)
    {
        return false;
    }
    let Ok(pairs) = serde_urlencoded::from_str::<Vec<(String, String)>>(&request.body) else {
        return false;
    };
    let mut values = BTreeMap::new();
    for (key, value) in pairs {
        if values.insert(key, value).is_some() {
            return false;
        }
    }
    let mut session_metadata = BTreeMap::new();
    let mut payment_metadata = BTreeMap::new();
    for (key, value) in &values {
        if let Some(name) = metadata_key(key, "payment_intent_data[metadata][") {
            payment_metadata.insert(name, value.as_str());
        } else if let Some(name) = metadata_key(key, "metadata[") {
            session_metadata.insert(name, value.as_str());
        } else if !FIXED_KEYS.contains(&key.as_str()) && key != "customer" {
            return false;
        }
    }
    let exact = |key: &str, value: &str| values.get(key).map(String::as_str) == Some(value);
    let url = |key: &str| {
        values
            .get(key)
            .and_then(|url| url.strip_prefix(origin))
            .is_some_and(return_path)
    };
    let name_ok = values
        .get("line_items[0][price_data][product_data][name]")
        .is_some_and(|name| !name.is_empty() && name.len() <= 100);
    exact("mode", "payment")
        && exact("payment_method_types[0]", "card")
        && exact("line_items[0][quantity]", "1")
        && exact("client_reference_id", expected.target_id)
        && exact(
            "line_items[0][price_data][unit_amount]",
            &expected.amount_minor.to_string(),
        )
        && exact("line_items[0][price_data][currency]", expected.currency)
        && name_ok
        && url("success_url")
        && url("cancel_url")
        && match expected.customer_id {
            Some(customer) => exact("customer", customer),
            None => !values.contains_key("customer"),
        }
        && session_metadata == payment_metadata
        && session_metadata.len() <= MAX_METADATA
        && session_metadata.get("purchase_id") == Some(&expected.purchase_id)
        && session_metadata.get(expected.ownership.metadata_key)
            == Some(&expected.ownership.metadata_value)
        && session_metadata.keys().all(|name| identifier(name))
}

const FIXED_KEYS: [&str; 9] = [
    "mode",
    "client_reference_id",
    "payment_method_types[0]",
    "line_items[0][quantity]",
    "line_items[0][price_data][currency]",
    "line_items[0][price_data][unit_amount]",
    "line_items[0][price_data][product_data][name]",
    "success_url",
    "cancel_url",
];

fn metadata_key<'a>(key: &'a str, prefix: &str) -> Option<&'a str> {
    key.strip_prefix(prefix)?.strip_suffix(']')
}

/// Authenticated provider lookup request. Transport and credentials stay host-owned.
pub fn session_lookup_request(session_id: &str) -> Result<Request, Error> {
    if !identifier(session_id) || !session_id.starts_with("cs_") {
        return Err(Error::InvalidInput);
    }
    Ok(Request {
        method: "GET",
        path: format!("/v1/checkout/sessions/{session_id}"),
        body: String::new(),
        idempotency_key: None,
        version: SupportedVersion::Checkout2024_06_20,
    })
}
