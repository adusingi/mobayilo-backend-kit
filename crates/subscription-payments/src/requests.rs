//! Provider requests: customer, billing portal and subscription Checkout.

use crate::fields::{prefixed_id, provider_id};
use crate::{Error, VERSION};
use stripe_protocol::Request;

#[derive(Clone, Copy, Debug)]
/// Inputs of [`customer_request`].
pub struct CustomerRequest<'a> {
    /// The host's user id, stored as `metadata[user_id]`.
    pub user_id: &'a str,
    /// The customer email: 1 to 320 bytes, no control characters.
    pub email: &'a str,
    /// Idempotency key; an [`identifier`](stripe_protocol::identifier).
    pub idempotency_key: &'a str,
}

/// Builds `POST /v1/customers` with the email and user id.
pub fn customer_request(input: CustomerRequest<'_>) -> Result<Request, Error> {
    if !provider_id(input.user_id)
        || input.email.is_empty()
        || input.email.len() > 320
        || input.email.bytes().any(|byte| byte.is_ascii_control())
        || !provider_id(input.idempotency_key)
    {
        return Err(Error::InvalidInput);
    }
    request(
        "/v1/customers",
        vec![("email", input.email), ("metadata[user_id]", input.user_id)],
        Some(input.idempotency_key),
    )
}

#[derive(Clone, Copy, Debug)]
/// Inputs of [`portal_request`].
pub struct PortalRequest<'a> {
    /// The customer (`cus_...`).
    pub customer_id: &'a str,
    /// HTTPS URL to return to; at most 512 bytes, no user info.
    pub return_url: &'a str,
}

/// Builds `POST /v1/billing_portal/sessions`. It has no idempotency key.
pub fn portal_request(input: PortalRequest<'_>) -> Result<Request, Error> {
    if !prefixed_id(input.customer_id, "cus_") || !return_url(input.return_url) {
        return Err(Error::InvalidInput);
    }
    request(
        "/v1/billing_portal/sessions",
        vec![
            ("customer", input.customer_id),
            ("return_url", input.return_url),
        ],
        None,
    )
}

#[derive(Clone, Copy, Debug)]
/// Inputs of [`checkout_request`].
pub struct CheckoutRequest<'a> {
    /// The customer (`cus_...`).
    pub customer_id: &'a str,
    /// The host's user id; `client_reference_id` and subscription metadata.
    pub user_id: &'a str,
    /// The monthly price (`price_...`); quantity is always 1.
    pub price_id: &'a str,
    /// Lowercase ISO 4217 currency.
    pub currency: &'a str,
    /// Trial length, 1 to 365 days; `None` for no trial.
    pub trial_days: Option<u16>,
    /// HTTPS URL after a successful Checkout.
    pub success_url: &'a str,
    /// HTTPS URL after a cancelled Checkout.
    pub cancel_url: &'a str,
    /// Idempotency key; an [`identifier`](stripe_protocol::identifier).
    pub idempotency_key: &'a str,
}

/// Builds `POST /v1/checkout/sessions` in subscription mode, with payment
/// method collection always on.
pub fn checkout_request(input: CheckoutRequest<'_>) -> Result<Request, Error> {
    if !prefixed_id(input.customer_id, "cus_")
        || !provider_id(input.user_id)
        || !prefixed_id(input.price_id, "price_")
        || input.currency.len() != 3
        || !input.currency.bytes().all(|byte| byte.is_ascii_lowercase())
        || input.trial_days.is_some_and(|days| days == 0 || days > 365)
        || !return_url(input.success_url)
        || !return_url(input.cancel_url)
        || !provider_id(input.idempotency_key)
    {
        return Err(Error::InvalidInput);
    }
    let mut pairs = vec![
        ("mode", "subscription"),
        ("customer", input.customer_id),
        ("client_reference_id", input.user_id),
        ("line_items[0][price]", input.price_id),
        ("line_items[0][quantity]", "1"),
        ("currency", input.currency),
        ("payment_method_collection", "always"),
        ("success_url", input.success_url),
        ("cancel_url", input.cancel_url),
        ("subscription_data[metadata][user_id]", input.user_id),
    ];
    let trial;
    if let Some(days) = input.trial_days {
        trial = days.to_string();
        pairs.push(("subscription_data[trial_period_days]", &trial));
    }
    request("/v1/checkout/sessions", pairs, Some(input.idempotency_key))
}

fn request(
    path: &str,
    pairs: Vec<(&str, &str)>,
    idempotency_key: Option<&str>,
) -> Result<Request, Error> {
    Ok(Request {
        method: "POST",
        path: path.into(),
        body: serde_urlencoded::to_string(pairs).map_err(|_| Error::InvalidInput)?,
        idempotency_key: idempotency_key.map(Into::into),
        version: VERSION,
    })
}

fn return_url(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("https://") else {
        return false;
    };
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .filter(|authority| !authority.is_empty());
    value.len() <= 512
        && authority.is_some_and(|authority| !authority.chars().any(|ch| matches!(ch, '@' | '\\')))
        && !value
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace())
}
