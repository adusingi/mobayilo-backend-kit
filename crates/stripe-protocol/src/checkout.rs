//! Checkout Session requests: build one, re-check a stored one, look one up.

use crate::{Error, Request, SupportedVersion, identifier};
use std::collections::BTreeMap;

/// Configured return origin. Local HTTP is impossible without choosing the
/// explicit loopback variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnOrigin<'a> {
    /// `https://host[:port]`, with no path, query, fragment or user info.
    ProductionHttps(&'a str),
    /// `http://127.0.0.1:port` or `http://localhost:port`, for local development only.
    ExplicitLocalLoopbackHttp(&'a str),
}

impl<'a> ReturnOrigin<'a> {
    fn checked(self) -> Result<&'a str, Error> {
        let (origin, host_start) = match self {
            Self::ProductionHttps(origin) if origin.starts_with("https://") => (origin, 8),
            Self::ExplicitLocalLoopbackHttp(origin)
                if origin.starts_with("http://127.0.0.1:")
                    || origin.starts_with("http://localhost:") =>
            {
                (origin, 7)
            }
            _ => return Err(Error::InvalidInput),
        };
        let host = &origin[host_start..];
        if origin.len() > 256
            || host.is_empty()
            || host.contains('/')
            || origin
                .bytes()
                .any(|byte| byte.is_ascii_whitespace() || b"?#\\@".contains(&byte))
        {
            return Err(Error::InvalidInput);
        }
        if matches!(self, Self::ExplicitLocalLoopbackHttp(_)) {
            let Some((name, port)) = host.rsplit_once(':') else {
                return Err(Error::InvalidInput);
            };
            if !matches!(name, "127.0.0.1" | "localhost")
                || port.is_empty()
                || !port.bytes().all(|byte| byte.is_ascii_digit())
                || port.parse::<u16>().ok().filter(|port| *port > 0).is_none()
            {
                return Err(Error::InvalidInput);
            }
        }
        Ok(origin)
    }
}

/// Exact application attribution selected by the host.
#[derive(Clone, Copy, Debug)]
pub struct Ownership<'a> {
    /// The metadata key that marks objects of this application. An
    /// [`identifier`](crate::identifier), and never `purchase_id`.
    pub metadata_key: &'a str,
    /// The expected value under `metadata_key`: 1 to 200 bytes, no NUL.
    pub metadata_value: &'a str,
}

impl Ownership<'_> {
    pub(crate) fn validate(self) -> Result<(), Error> {
        if !identifier(self.metadata_key)
            || self.metadata_key == "purchase_id"
            || self.metadata_value.is_empty()
            || self.metadata_value.len() > 200
            || self.metadata_value.contains('\0')
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

/// Inputs for a one-time Checkout Session request. Prices and product meaning
/// are supplied by the host and are not reusable-core constants.
pub struct Checkout<'a> {
    /// Idempotency key for the creation request; an [`identifier`](crate::identifier).
    pub idempotency_key: &'a str,
    /// The host's purchase id, written to `metadata[purchase_id]`.
    pub purchase_id: &'a str,
    /// The host's account or target id, sent as `client_reference_id`.
    pub target_id: &'a str,
    /// An existing Stripe customer (`cus_...`), if the host has one.
    pub customer_id: Option<&'a str>,
    /// Price in the currency's minor unit; 1 to `i32::MAX`.
    pub amount_minor: i64,
    /// Three lowercase ASCII letters (ISO 4217), for example `usd`.
    pub currency: &'a str,
    /// Line item name shown on the Checkout page; 1 to 100 bytes.
    pub product_name: &'a str,
    /// The trusted origin for the return URLs.
    pub origin: ReturnOrigin<'a>,
    /// Path on `origin` after payment; starts with one `/`, no `#`, `\` or whitespace.
    pub success_path: &'a str,
    /// Path on `origin` after cancel; same rules as `success_path`.
    pub cancel_path: &'a str,
    /// The ownership marker written to the session and payment metadata.
    pub ownership: Ownership<'a>,
    /// Extra metadata; at most 10 entries besides `purchase_id` and the ownership
    /// key, which it must not contain.
    pub metadata: BTreeMap<String, String>,
}

pub(crate) fn currency(value: &str) -> bool {
    value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_lowercase())
}

fn return_path(value: &str) -> bool {
    value.starts_with('/')
        && !value.starts_with("//")
        && value.len() <= 256
        && !value.bytes().any(|byte| {
            byte.is_ascii_control() || byte.is_ascii_whitespace() || b"\\#".contains(&byte)
        })
}

fn add_metadata(
    pairs: &mut Vec<(String, String)>,
    prefix: &str,
    values: &BTreeMap<String, String>,
) -> Result<(), Error> {
    if values.len() > 12 {
        return Err(Error::InvalidInput);
    }
    for (key, value) in values {
        if !identifier(key) || value.len() > 200 || value.contains('\0') {
            return Err(Error::InvalidInput);
        }
        pairs.push((format!("{prefix}[{key}]"), value.clone()));
    }
    Ok(())
}

/// Builds the canonical request that the host persists before transport.
pub fn checkout_request(input: Checkout<'_>) -> Result<Request, Error> {
    input.ownership.validate()?;
    let origin = input.origin.checked()?;
    if !identifier(input.idempotency_key)
        || !identifier(input.purchase_id)
        || !identifier(input.target_id)
        || input.customer_id.is_some_and(|value| !identifier(value))
        || input.amount_minor <= 0
        || input.amount_minor > i64::from(i32::MAX)
        || !currency(input.currency)
        || input.product_name.is_empty()
        || input.product_name.len() > 100
        || !return_path(input.success_path)
        || !return_path(input.cancel_path)
    {
        return Err(Error::InvalidInput);
    }

    let mut pairs = vec![
        ("mode".into(), "payment".into()),
        ("client_reference_id".into(), input.target_id.into()),
        ("payment_method_types[0]".into(), "card".into()),
        ("line_items[0][quantity]".into(), "1".into()),
        (
            "line_items[0][price_data][currency]".into(),
            input.currency.into(),
        ),
        (
            "line_items[0][price_data][unit_amount]".into(),
            input.amount_minor.to_string(),
        ),
        (
            "line_items[0][price_data][product_data][name]".into(),
            input.product_name.into(),
        ),
        (
            "success_url".into(),
            format!("{origin}{}", input.success_path),
        ),
        (
            "cancel_url".into(),
            format!("{origin}{}", input.cancel_path),
        ),
    ];
    if let Some(customer) = input.customer_id {
        pairs.push(("customer".into(), customer.into()));
    }
    let mut metadata = input.metadata;
    if metadata.contains_key("purchase_id") || metadata.contains_key(input.ownership.metadata_key) {
        return Err(Error::InvalidInput);
    }
    metadata.insert("purchase_id".into(), input.purchase_id.into());
    metadata.insert(
        input.ownership.metadata_key.into(),
        input.ownership.metadata_value.into(),
    );
    add_metadata(&mut pairs, "metadata", &metadata)?;
    add_metadata(&mut pairs, "payment_intent_data[metadata]", &metadata)?;

    Ok(Request {
        method: "POST",
        path: "/v1/checkout/sessions".into(),
        body: serde_urlencoded::to_string(pairs).map_err(|_| Error::InvalidInput)?,
        idempotency_key: Some(input.idempotency_key.into()),
        version: SupportedVersion::Checkout2024_06_20,
    })
}

/// Economic identity expected in a previously persisted canonical request.
pub struct ExpectedCheckoutRequest<'a> {
    /// The idempotency key the request must carry.
    pub idempotency_key: &'a str,
    /// The purchase id in both metadata maps.
    pub purchase_id: &'a str,
    /// The `client_reference_id`.
    pub target_id: &'a str,
    /// The customer; `None` means the request must have no customer.
    pub customer_id: Option<&'a str>,
    /// The unit amount in minor units.
    pub amount_minor: i64,
    /// The currency.
    pub currency: &'a str,
}

/// Revalidates identity-bearing fields of a stored request before retry.
/// Duplicate form keys are rejected instead of being resolved by ordering.
pub fn checkout_request_matches(request: &Request, expected: ExpectedCheckoutRequest<'_>) -> bool {
    if request.method != "POST"
        || request.path != "/v1/checkout/sessions"
        || request.idempotency_key.as_deref() != Some(expected.idempotency_key)
        || request.version != SupportedVersion::Checkout2024_06_20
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
    let exact = |key: &str, value: &str| values.get(key).map(String::as_str) == Some(value);
    exact("mode", "payment")
        && exact("client_reference_id", expected.target_id)
        && exact(
            "line_items[0][price_data][unit_amount]",
            &expected.amount_minor.to_string(),
        )
        && exact("line_items[0][price_data][currency]", expected.currency)
        && exact("metadata[purchase_id]", expected.purchase_id)
        && exact(
            "payment_intent_data[metadata][purchase_id]",
            expected.purchase_id,
        )
        && match expected.customer_id {
            Some(customer) => exact("customer", customer),
            None => !values.contains_key("customer"),
        }
}

/// Authenticated provider lookup request. Transport and credentials stay host-owned.
pub fn session_lookup_request(session_id: &str) -> Result<Request, Error> {
    if !identifier(session_id) {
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
