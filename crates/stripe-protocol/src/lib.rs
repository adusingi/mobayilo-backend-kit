//! Runtime-neutral Stripe protocol facts for one-time top-ups.
//!
//! Hosts own credentials, clocks, transport, persistence, account mapping,
//! authorization, product policy and refund policy. Requests carry an explicit
//! supported Stripe version. A [`VerifiedEnvelope`] can only be created by
//! raw-body signature verification, so later modules can reuse the HMAC and
//! envelope checks without reimplementing them.

use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Largest accepted webhook or authenticated lookup body.
pub const MAX_BODY_BYTES: usize = 64 * 1024;
/// Maximum accepted difference between provider and host epoch seconds.
pub const SIGNATURE_TOLERANCE_SECONDS: u64 = 300;
/// Stripe may discard idempotency keys after at least this interval.
pub const IDEMPOTENCY_WINDOW_SECONDS: i64 = 24 * 60 * 60;

/// Provider response schema explicitly supported by this module.
///
/// Each product schema has an explicit variant; parsers must reject variants
/// belonging to another product instead of silently reinterpreting them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportedVersion {
    Checkout2024_06_20,
    Subscription2026_08_26Dahlia,
}

impl SupportedVersion {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Checkout2024_06_20 => "2024-06-20",
            Self::Subscription2026_08_26Dahlia => "2026-08-26.dahlia",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    Signature,
    Envelope,
    Identity,
    Mode,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}

/// Canonical provider request. The host adds credentials during transport.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    pub path: String,
    pub body: String,
    pub idempotency_key: Option<String>,
    pub version: SupportedVersion,
}

/// Configured return origin. Local HTTP is impossible without choosing the
/// explicit loopback variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnOrigin<'a> {
    ProductionHttps(&'a str),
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
    pub metadata_key: &'a str,
    pub metadata_value: &'a str,
}

impl Ownership<'_> {
    fn validate(self) -> Result<(), Error> {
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
    pub idempotency_key: &'a str,
    pub purchase_id: &'a str,
    pub target_id: &'a str,
    pub customer_id: Option<&'a str>,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub product_name: &'a str,
    pub origin: ReturnOrigin<'a>,
    pub success_path: &'a str,
    pub cancel_path: &'a str,
    pub ownership: Ownership<'a>,
    pub metadata: BTreeMap<String, String>,
}

pub fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

fn currency(value: &str) -> bool {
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
    pub idempotency_key: &'a str,
    pub purchase_id: &'a str,
    pub target_id: &'a str,
    pub customer_id: Option<&'a str>,
    pub amount_minor: i64,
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

pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Signature-verified, version-checked provider envelope. This is the reusable
/// seam for later protocol parsers, including subscriptions.
#[derive(Clone, Debug)]
pub struct VerifiedEnvelope {
    id: String,
    payload_digest: String,
    version: SupportedVersion,
    livemode: bool,
    event_type: String,
    event_created: Option<i64>,
    object: Value,
}

impl VerifiedEnvelope {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn digest(&self) -> &str {
        &self.payload_digest
    }

    pub fn version(&self) -> SupportedVersion {
        self.version
    }

    pub fn livemode(&self) -> bool {
        self.livemode
    }

    pub fn event_type(&self) -> &str {
        &self.event_type
    }

    /// Provider event creation time, when present. Consumers must not use it
    /// as subscription state ordering; it is receipt/audit data only.
    pub fn event_created(&self) -> Option<i64> {
        self.event_created
    }

    pub fn object(&self) -> &Value {
        &self.object
    }
}

/// Verifies the raw body with any currently accepted secret, bounds timestamp
/// skew, and requires the explicitly selected event schema.
pub fn verify_envelope(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    version: SupportedVersion,
) -> Result<VerifiedEnvelope, Error> {
    if raw.len() > MAX_BODY_BYTES
        || signature_header.len() > 4096
        || secrets.is_empty()
        || secrets.len() > 4
        || now < 0
    {
        return Err(Error::Signature);
    }
    let mut timestamp = None;
    let mut signatures = Vec::new();
    for field in signature_header.split(',') {
        let (key, value) = field.trim().split_once('=').ok_or(Error::Signature)?;
        match key {
            "t" => {
                if timestamp.is_some()
                    || value.is_empty()
                    || !value.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(Error::Signature);
                }
                timestamp = Some(value.parse::<i64>().map_err(|_| Error::Signature)?);
            }
            "v1" => {
                if signatures.len() >= 16 || value.len() != 64 {
                    return Err(Error::Signature);
                }
                let mut signature = [0_u8; 32];
                for (index, chunk) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                    let text = std::str::from_utf8(chunk).map_err(|_| Error::Signature)?;
                    signature[index] =
                        u8::from_str_radix(text, 16).map_err(|_| Error::Signature)?;
                }
                signatures.push(signature);
            }
            _ => {}
        }
    }
    let timestamp = timestamp.ok_or(Error::Signature)?;
    if timestamp < 0
        || now.abs_diff(timestamp) > SIGNATURE_TOLERANCE_SECONDS
        || signatures.is_empty()
    {
        return Err(Error::Signature);
    }
    let mut valid = false;
    for secret in secrets {
        if !(16..=256).contains(&secret.len()) {
            return Err(Error::Signature);
        }
        let mut mac = Hmac::<Sha256>::new_from_slice(secret).map_err(|_| Error::Signature)?;
        mac.update(format!("{timestamp}.").as_bytes());
        mac.update(raw);
        for signature in &signatures {
            valid |= mac.clone().verify_slice(signature).is_ok();
        }
    }
    if !valid {
        return Err(Error::Signature);
    }

    let envelope: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if string(&envelope, "object")? != "event"
        || string(&envelope, "api_version")? != version.as_str()
    {
        return Err(Error::Envelope);
    }
    let id = required_id(&envelope, "id")?;
    let livemode = envelope
        .get("livemode")
        .and_then(Value::as_bool)
        .ok_or(Error::Envelope)?;
    let event_type = string(&envelope, "type")?.to_owned();
    let event_created = match envelope.get("created") {
        None => None,
        Some(value) => Some(value.as_i64().ok_or(Error::Envelope)?),
    };
    let object = envelope
        .get("data")
        .and_then(|data| data.get("object"))
        .cloned()
        .ok_or(Error::Envelope)?;
    Ok(VerifiedEnvelope {
        id,
        payload_digest: digest(raw),
        version,
        livemode,
        event_type,
        event_created,
        object,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    Paid,
    Pending,
    Failed,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionFact {
    pub session_id: String,
    pub purchase_id: String,
    pub target_id: String,
    pub customer_id: Option<String>,
    pub payment_id: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub livemode: bool,
    pub state: SessionState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefundFact {
    pub payment_id: String,
    pub currency: String,
    pub charged_minor: i64,
    pub refunded_minor: i64,
    pub livemode: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopupFact {
    Session(SessionFact),
    Refund(RefundFact),
    Ignored,
}

#[derive(Clone, Debug)]
pub struct VerifiedTopupEvent {
    envelope: VerifiedEnvelope,
    fact: TopupFact,
}

impl VerifiedTopupEvent {
    pub fn id(&self) -> &str {
        self.envelope.id()
    }

    pub fn digest(&self) -> &str {
        self.envelope.digest()
    }

    pub fn version(&self) -> SupportedVersion {
        self.envelope.version()
    }

    pub fn livemode(&self) -> bool {
        self.envelope.livemode()
    }

    pub fn fact(&self) -> &TopupFact {
        &self.fact
    }
}

/// Verifies a webhook and interprets only one-time top-up facts. Recognized
/// foreign Checkout events are inert. Once the ownership marker matches,
/// malformed facts are errors rather than ignored events.
pub fn verify_topup_event(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    version: SupportedVersion,
    ownership: Ownership<'_>,
) -> Result<VerifiedTopupEvent, Error> {
    ownership.validate()?;
    if version != SupportedVersion::Checkout2024_06_20 {
        return Err(Error::Envelope);
    }
    let envelope = verify_envelope(raw, signature_header, secrets, now, version)?;
    let fact = match envelope.event_type() {
        "checkout.session.completed"
        | "checkout.session.async_payment_succeeded"
        | "checkout.session.async_payment_failed"
        | "checkout.session.expired" => {
            validate_object_mode(envelope.object(), "checkout.session", envelope.livemode())?;
            if !is_owned(envelope.object(), ownership)? {
                TopupFact::Ignored
            } else {
                let mut fact = session_fact(envelope.object())?;
                fact.state = match envelope.event_type() {
                    "checkout.session.async_payment_succeeded"
                        if fact.state == SessionState::Paid =>
                    {
                        SessionState::Paid
                    }
                    "checkout.session.async_payment_failed" => SessionState::Failed,
                    "checkout.session.expired" if fact.state == SessionState::Expired => {
                        SessionState::Expired
                    }
                    "checkout.session.completed"
                        if matches!(fact.state, SessionState::Paid | SessionState::Pending) =>
                    {
                        fact.state
                    }
                    _ => return Err(Error::Envelope),
                };
                TopupFact::Session(fact)
            }
        }
        "charge.refunded" => {
            validate_object_mode(envelope.object(), "charge", envelope.livemode())?;
            TopupFact::Refund(refund_fact(envelope.object())?)
        }
        _ => TopupFact::Ignored,
    };
    Ok(VerifiedTopupEvent { envelope, fact })
}

/// Parses a Checkout response received through an authenticated, owned
/// provider transport. This function does not authenticate the transport.
pub fn parse_authenticated_topup_lookup(
    raw: &[u8],
    version: SupportedVersion,
    ownership: Ownership<'_>,
) -> Result<VerifiedTopupEvent, Error> {
    ownership.validate()?;
    if version != SupportedVersion::Checkout2024_06_20 {
        return Err(Error::Envelope);
    }
    if raw.len() > MAX_BODY_BYTES {
        return Err(Error::Envelope);
    }
    let object: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if !is_owned(&object, ownership)? {
        return Err(Error::Identity);
    }
    let fact = session_fact(&object)?;
    let payload_digest = digest(raw);
    Ok(VerifiedTopupEvent {
        envelope: VerifiedEnvelope {
            id: format!("lookup_{payload_digest}"),
            payload_digest,
            version,
            livemode: fact.livemode,
            event_type: "authenticated.checkout.session.lookup".into(),
            event_created: None,
            object,
        },
        fact: TopupFact::Session(fact),
    })
}

/// Extracts an account ID from an authenticated `GET /v1/account` response.
/// Comparing it to configured ownership remains the host's responsibility.
pub fn authenticated_account_id(raw: &[u8]) -> Result<String, Error> {
    if raw.len() > MAX_BODY_BYTES {
        return Err(Error::Envelope);
    }
    let value: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if string(&value, "object")? != "account" {
        return Err(Error::Envelope);
    }
    let id = required_id(&value, "id")?;
    if !id.starts_with("acct_") {
        return Err(Error::Identity);
    }
    Ok(id)
}

fn validate_object_mode(value: &Value, object: &str, livemode: bool) -> Result<(), Error> {
    if string(value, "object")? != object {
        return Err(Error::Envelope);
    }
    if value.get("livemode").and_then(Value::as_bool) != Some(livemode) {
        return Err(Error::Mode);
    }
    Ok(())
}

fn is_owned(value: &Value, ownership: Ownership<'_>) -> Result<bool, Error> {
    let Some(metadata) = value.get("metadata") else {
        return Ok(false);
    };
    let metadata = metadata.as_object().ok_or(Error::Envelope)?;
    match metadata.get(ownership.metadata_key) {
        None => Ok(false),
        Some(value) => value
            .as_str()
            .map(|value| value == ownership.metadata_value)
            .ok_or(Error::Envelope),
    }
}

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::Envelope)
}

fn number(value: &Value, key: &str) -> Result<i64, Error> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or(Error::Envelope)
}

fn required_id(value: &Value, key: &str) -> Result<String, Error> {
    optional_id(value.get(key))?.ok_or(Error::Identity)
}

fn optional_id(value: Option<&Value>) -> Result<Option<String>, Error> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let id = value
        .as_str()
        .or_else(|| value.get("id").and_then(Value::as_str))
        .ok_or(Error::Identity)?;
    if !identifier(id) {
        return Err(Error::Identity);
    }
    Ok(Some(id.into()))
}

fn session_fact(value: &Value) -> Result<SessionFact, Error> {
    if string(value, "object")? != "checkout.session" || string(value, "mode")? != "payment" {
        return Err(Error::Envelope);
    }
    let status = string(value, "status")?;
    let payment_status = string(value, "payment_status")?;
    let state = match (status, payment_status) {
        ("complete", "paid") => SessionState::Paid,
        ("open" | "complete", "unpaid" | "no_payment_required") => SessionState::Pending,
        ("expired", "unpaid" | "no_payment_required") => SessionState::Expired,
        _ => return Err(Error::Envelope),
    };
    let amount_minor = number(value, "amount_total")?;
    let currency_value = string(value, "currency")?;
    if amount_minor <= 0 || !currency(currency_value) {
        return Err(Error::Envelope);
    }
    Ok(SessionFact {
        session_id: required_id(value, "id")?,
        purchase_id: value
            .get("metadata")
            .and_then(|metadata| metadata.get("purchase_id"))
            .map(|id| optional_id(Some(id)))
            .transpose()?
            .flatten()
            .ok_or(Error::Identity)?,
        target_id: required_id(value, "client_reference_id")?,
        customer_id: optional_id(value.get("customer"))?,
        payment_id: optional_id(value.get("payment_intent"))?,
        amount_minor,
        currency: currency_value.into(),
        livemode: value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or(Error::Envelope)?,
        state,
    })
}

fn refund_fact(value: &Value) -> Result<RefundFact, Error> {
    let amount = number(value, "amount")?;
    let captured = number(value, "amount_captured")?;
    let refunded = number(value, "amount_refunded")?;
    let currency_value = string(value, "currency")?;
    if value.get("paid").and_then(Value::as_bool) != Some(true)
        || value.get("captured").and_then(Value::as_bool) != Some(true)
        || amount <= 0
        || captured != amount
        || refunded <= 0
        || refunded > captured
        || !currency(currency_value)
    {
        return Err(Error::Envelope);
    }
    Ok(RefundFact {
        payment_id: required_id(value, "payment_intent")?,
        currency: currency_value.into(),
        charged_minor: captured,
        refunded_minor: refunded,
        livemode: value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or(Error::Envelope)?,
    })
}
