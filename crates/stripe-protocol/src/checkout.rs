//! Checkout Session requests: the trusted return origin, the ownership
//! marker, idempotency keys and the canonical creation request.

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
    /// The absolute URL of `path` on this origin. `path` starts with one `/`
    /// and has no `#`, backslash, whitespace or control character, so the URL
    /// cannot leave the origin (no open redirect).
    pub fn url(self, path: &str) -> Result<String, Error> {
        let origin = self.checked()?;
        if !return_path(path) {
            return Err(Error::InvalidInput);
        }
        Ok(format!("{origin}{path}"))
    }

    pub(crate) fn checked(self) -> Result<&'a str, Error> {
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
    /// The expected value under `metadata_key`, unique to this application
    /// on the Stripe account: an [`identifier`](crate::identifier) of at most
    /// 64 bytes. It also prefixes every idempotency key.
    pub metadata_value: &'a str,
}

impl Ownership<'_> {
    /// Checks the marker: both parts are identifiers, the value has at most
    /// 64 bytes, and the key is not one of the reserved keys `purchase_id`
    /// and `user_id`.
    pub fn validate(self) -> Result<(), Error> {
        if !identifier(self.metadata_key)
            || matches!(self.metadata_key, "purchase_id" | "user_id")
            || !identifier(self.metadata_value)
            || self.metadata_value.len() > 64
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

/// The idempotency key of one request: `{application}_{kind}_{attempt}`.
///
/// Stripe scopes keys only by account, so the application marker keeps two
/// applications on one account apart, and `attempt` (a purchase id or a
/// Checkout attempt id) keeps two attempts apart. `kind` is a short
/// identifier such as `topup` or `checkout`. The result is an
/// [`identifier`](crate::identifier) of at most 200 bytes.
pub fn idempotency_key(
    ownership: Ownership<'_>,
    kind: &str,
    attempt: &str,
) -> Result<String, Error> {
    ownership.validate()?;
    let key = format!("{}_{kind}_{attempt}", ownership.metadata_value);
    if !identifier(kind) || !identifier(attempt) || !identifier(&key) {
        return Err(Error::InvalidInput);
    }
    Ok(key)
}

/// Inputs for a one-time Checkout Session request. Prices and product meaning
/// are supplied by the host and are not reusable-core constants.
pub struct Checkout<'a> {
    /// The host's purchase id, written to `metadata[purchase_id]`. The
    /// idempotency key is [`idempotency_key`]`(ownership, "topup", purchase_id)`.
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

/// Most metadata entries of a top-up request: 10 extra, plus `purchase_id`
/// and the ownership key.
pub(crate) const MAX_METADATA: usize = 12;

pub(crate) fn currency(value: &str) -> bool {
    value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_lowercase())
}

pub(crate) fn return_path(value: &str) -> bool {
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
    if values.len() > MAX_METADATA {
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
    let key = idempotency_key(input.ownership, "topup", input.purchase_id)?;
    let origin = input.origin.checked()?;
    if !identifier(input.purchase_id)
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
        idempotency_key: Some(key),
        version: SupportedVersion::Checkout2024_06_20,
    })
}
