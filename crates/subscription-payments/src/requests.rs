//! Provider requests: customer, billing portal and subscription Checkout.
//!
//! Every request carries the application's ownership marker, return URLs
//! are paths on the configured origin (no open redirect), and idempotency
//! keys are `{application}_{kind}_{attempt}`.

use crate::fields::{prefixed_id, provider_id};
use crate::{Error, VERSION};
use stripe_protocol::{Ownership, Request, ReturnOrigin, idempotency_key};

#[derive(Clone, Copy)]
/// Inputs of [`customer_request`]. `Debug` prints the email's length only.
pub struct CustomerRequest<'a> {
    /// The host's user id, stored as `metadata[user_id]`; also part of the
    /// idempotency key, so one user gets one customer.
    pub user_id: &'a str,
    /// The customer email: 1 to 320 bytes, no control characters.
    pub email: &'a str,
    /// The ownership marker, written to the customer's metadata.
    pub ownership: Ownership<'a>,
    /// The attempt number, 1 for the first request of the user. The key
    /// is `{application}_customer_{user_id}_{attempt}`. Keep the number on
    /// every retry and in every tab (Stripe then makes one customer); take
    /// the next number only after Stripe refused the request (a 4xx answer,
    /// for example a bad email), because Stripe answers a reused key with
    /// the first answer, or refuses changed parameters, for 24 hours
    /// (finding R-N6).
    pub attempt: u32,
}

impl std::fmt::Debug for CustomerRequest<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CustomerRequest")
            .field("user_id", &self.user_id)
            .field("email_bytes", &self.email.len())
            .field("ownership", &self.ownership)
            .field("attempt", &self.attempt)
            .finish()
    }
}

/// Builds `POST /v1/customers` with the email, the user id and the marker.
pub fn customer_request(input: CustomerRequest<'_>) -> Result<Request, Error> {
    if input.attempt == 0 {
        return Err(Error::InvalidInput);
    }
    let attempt = format!("{}_{}", input.user_id, input.attempt);
    let key =
        idempotency_key(input.ownership, "customer", &attempt).map_err(|_| Error::InvalidInput)?;
    if !provider_id(input.user_id)
        || input.email.is_empty()
        || input.email.len() > 320
        || input.email.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(Error::InvalidInput);
    }
    let marker = format!("metadata[{}]", input.ownership.metadata_key);
    request(
        "/v1/customers",
        vec![
            ("email", input.email),
            ("metadata[user_id]", input.user_id),
            (&marker, input.ownership.metadata_value),
        ],
        Some(key),
    )
}

#[derive(Clone, Copy, Debug)]
/// Inputs of [`portal_request`].
pub struct PortalRequest<'a> {
    /// The customer (`cus_...`).
    pub customer_id: &'a str,
    /// The configured origin of the return URL.
    pub origin: ReturnOrigin<'a>,
    /// The path to return to on `origin`.
    pub return_path: &'a str,
}

/// Builds `POST /v1/billing_portal/sessions`. It has no idempotency key.
pub fn portal_request(input: PortalRequest<'_>) -> Result<Request, Error> {
    let url = input
        .origin
        .url(input.return_path)
        .map_err(|_| Error::InvalidInput)?;
    if !prefixed_id(input.customer_id, "cus_") {
        return Err(Error::InvalidInput);
    }
    request(
        "/v1/billing_portal/sessions",
        vec![("customer", input.customer_id), ("return_url", &url)],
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
    /// The configured origin of both return URLs.
    pub origin: ReturnOrigin<'a>,
    /// Path on `origin` after a successful Checkout.
    pub success_path: &'a str,
    /// Path on `origin` after a cancelled Checkout.
    pub cancel_path: &'a str,
    /// The ownership marker, written to the session and to the subscription.
    pub ownership: Ownership<'a>,
    /// The host's id of this Checkout attempt; a new one for every new
    /// attempt. The idempotency key is `{application}_checkout_{attempt_id}`.
    /// It must never repeat for the user, not only differ from the last
    /// attempt ([`crate::plan_checkout`] can compare only the last one):
    /// use the primary key of the stored attempt row, or a random id.
    pub attempt_id: &'a str,
}

/// Builds `POST /v1/checkout/sessions` in subscription mode, with payment
/// method collection always on.
pub fn checkout_request(input: CheckoutRequest<'_>) -> Result<Request, Error> {
    let key = checkout_key(input)?;
    let success = input.origin.url(input.success_path);
    let cancel = input.origin.url(input.cancel_path);
    let (Ok(success), Ok(cancel)) = (success, cancel) else {
        return Err(Error::InvalidInput);
    };
    if !prefixed_id(input.customer_id, "cus_")
        || !provider_id(input.user_id)
        || !prefixed_id(input.price_id, "price_")
        || input.currency.len() != 3
        || !input.currency.bytes().all(|byte| byte.is_ascii_lowercase())
        || input.trial_days.is_some_and(|days| days == 0 || days > 365)
    {
        return Err(Error::InvalidInput);
    }
    let session_marker = format!("metadata[{}]", input.ownership.metadata_key);
    let subscription_marker = format!(
        "subscription_data[metadata][{}]",
        input.ownership.metadata_key
    );
    let mut pairs = vec![
        ("mode", "subscription"),
        ("customer", input.customer_id),
        ("client_reference_id", input.user_id),
        ("line_items[0][price]", input.price_id),
        ("line_items[0][quantity]", "1"),
        ("currency", input.currency),
        ("payment_method_collection", "always"),
        ("success_url", &success),
        ("cancel_url", &cancel),
        (&session_marker, input.ownership.metadata_value),
        ("subscription_data[metadata][user_id]", input.user_id),
        (&subscription_marker, input.ownership.metadata_value),
    ];
    let trial;
    if let Some(days) = input.trial_days {
        trial = days.to_string();
        pairs.push(("subscription_data[trial_period_days]", &trial));
    }
    request("/v1/checkout/sessions", pairs, Some(key))
}

/// The idempotency key of a Checkout attempt.
pub(crate) fn checkout_key(input: CheckoutRequest<'_>) -> Result<String, Error> {
    idempotency_key(input.ownership, "checkout", input.attempt_id).map_err(|_| Error::InvalidInput)
}

fn request(
    path: &str,
    pairs: Vec<(&str, &str)>,
    idempotency_key: Option<String>,
) -> Result<Request, Error> {
    Ok(Request {
        method: "POST",
        path: path.into(),
        body: serde_urlencoded::to_string(pairs).map_err(|_| Error::InvalidInput)?,
        idempotency_key,
        version: VERSION,
    })
}
