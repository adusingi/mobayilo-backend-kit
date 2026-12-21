//! Runtime-neutral monthly-subscription checkout and lifecycle decisions.
//!
//! Hosts own transport, credentials, clocks, persistence, locks, access policy,
//! beta grants, identifiers, prices, trial duration, and provider pagination.
//! This crate pins subscription facts to Stripe `2026-08-26.dahlia`. Since
//! `2025-03-31.basil` the billing period end is on the subscription item rather
//! than the subscription, and since `2025-09-30.clover` subscriptions made by
//! Checkout use flexible billing mode. One monthly price with quantity one reads
//! the same facts in either mode.

use serde_json::Value;
use stripe_protocol::{IDEMPOTENCY_WINDOW_SECONDS, Request, SupportedVersion, VerifiedEnvelope};

pub const VERSION: SupportedVersion = SupportedVersion::Subscription2026_08_26Dahlia;
pub const OLD_ATTEMPT_RECONCILIATION_SECONDS: i64 = IDEMPOTENCY_WINDOW_SECONDS;
pub const MAX_EPOCH_SECONDS: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    InvalidVersion,
    InvalidEvent,
    InvalidProviderFact,
    IncompleteHistory,
    MissingCurrentSubscription,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Active,
    Trialing,
    PastDue,
    Unpaid,
    Incomplete,
    IncompleteExpired,
    Paused,
    Canceled,
}

impl Status {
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

    pub const fn terminal(self) -> bool {
        matches!(self, Self::IncompleteExpired | Self::Canceled)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionFact {
    pub subscription_id: String,
    pub customer_id: String,
    pub user_id: String,
    pub price_id: String,
    pub quantity: i64,
    pub livemode: bool,
    pub created: i64,
    pub status: Status,
    pub trial_start: Option<i64>,
    pub trial_end: Option<i64>,
    pub current_period_end: i64,
    pub cancel_at_period_end: bool,
}

impl SubscriptionFact {
    pub fn used_trial(&self) -> bool {
        self.trial_start.is_some() || self.trial_end.is_some()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExpectedSubscription<'a> {
    pub customer_id: &'a str,
    pub user_id: &'a str,
    pub price_id: &'a str,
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

#[derive(Clone, Debug)]
pub struct VerifiedLifecycleEvent {
    envelope: VerifiedEnvelope,
    incoming: Option<SubscriptionFact>,
}

impl VerifiedLifecycleEvent {
    pub fn recognized(&self) -> bool {
        self.incoming.is_some()
    }

    pub fn id(&self) -> &str {
        self.envelope.id()
    }

    pub fn digest(&self) -> &str {
        self.envelope.digest()
    }

    pub fn event_type(&self) -> &str {
        self.envelope.event_type()
    }

    pub fn event_created(&self) -> Option<i64> {
        self.envelope.event_created()
    }

    pub fn incoming(&self) -> Option<&SubscriptionFact> {
        self.incoming.as_ref()
    }
}

/// Verifies the raw body through `stripe-protocol`'s single HMAC implementation.
/// Unknown event kinds are inert. Recognized events require complete owned data.
pub fn verify_lifecycle_event(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    version: SupportedVersion,
    expected: ExpectedSubscription<'_>,
) -> Result<VerifiedLifecycleEvent, Error> {
    if version != VERSION {
        return Err(Error::InvalidVersion);
    }
    let envelope = stripe_protocol::verify_envelope(raw, signature_header, secrets, now, version)
        .map_err(|_| Error::InvalidEvent)?;
    let recognized = matches!(
        envelope.event_type(),
        "customer.subscription.created"
            | "customer.subscription.updated"
            | "customer.subscription.deleted"
            | "customer.subscription.paused"
            | "customer.subscription.resumed"
    );
    if !recognized {
        return Ok(VerifiedLifecycleEvent {
            envelope,
            incoming: None,
        });
    }
    if !envelope.id().starts_with("evt_")
        || envelope
            .event_created()
            .is_none_or(|created| !valid_time(created))
        || envelope.livemode() != expected.livemode
    {
        return Err(Error::InvalidEvent);
    }
    let incoming = parse_fact(envelope.object(), expected)?;
    Ok(VerifiedLifecycleEvent {
        envelope,
        incoming: Some(incoming),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub id: String,
    pub digest: String,
    pub event_type: String,
    pub event_created: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleReason {
    CurrentNonterminalWins,
    OlderReplacement,
    EqualCreatedTerminalReplacement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleEffect {
    Apply(SubscriptionFact),
    RecordOnly(LifecycleReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifecycleDecision {
    pub receipt: Receipt,
    pub effect: LifecycleEffect,
}

#[derive(Clone, Copy, Debug)]
pub enum CurrentState<'a> {
    NoLocalSubscription,
    IncomingIsCurrent,
    Replacement { current: &'a SubscriptionFact },
}

/// Chooses current subscription state from provider facts fetched while the
/// host holds its local serialization lock. Event creation time is audit-only.
pub fn decide_lifecycle(
    event: &VerifiedLifecycleEvent,
    latest_incoming: &SubscriptionFact,
    current: CurrentState<'_>,
) -> Result<Option<LifecycleDecision>, Error> {
    let Some(snapshot) = event.incoming() else {
        return Ok(None);
    };
    let event_created = event.event_created().ok_or(Error::InvalidEvent)?;
    if latest_incoming.subscription_id != snapshot.subscription_id
        || latest_incoming.customer_id != snapshot.customer_id
        || latest_incoming.user_id != snapshot.user_id
        || latest_incoming.price_id != snapshot.price_id
        || latest_incoming.quantity != 1
        || latest_incoming.livemode != snapshot.livemode
    {
        return Err(Error::InvalidProviderFact);
    }
    validate_fact(latest_incoming)?;

    let effect = match current {
        CurrentState::NoLocalSubscription | CurrentState::IncomingIsCurrent => {
            LifecycleEffect::Apply(latest_incoming.clone())
        }
        CurrentState::Replacement { current } => {
            validate_fact(current)?;
            if current.subscription_id == latest_incoming.subscription_id {
                return Err(Error::MissingCurrentSubscription);
            }
            if current.customer_id != latest_incoming.customer_id
                || current.user_id != latest_incoming.user_id
                || current.price_id != latest_incoming.price_id
                || current.livemode != latest_incoming.livemode
            {
                return Err(Error::InvalidProviderFact);
            }
            if !current.status.terminal() {
                LifecycleEffect::RecordOnly(LifecycleReason::CurrentNonterminalWins)
            } else if latest_incoming.created < current.created {
                LifecycleEffect::RecordOnly(LifecycleReason::OlderReplacement)
            } else if latest_incoming.created == current.created
                && latest_incoming.status.terminal()
            {
                LifecycleEffect::RecordOnly(LifecycleReason::EqualCreatedTerminalReplacement)
            } else {
                LifecycleEffect::Apply(latest_incoming.clone())
            }
        }
    };
    Ok(Some(LifecycleDecision {
        receipt: Receipt {
            id: event.id().into(),
            digest: event.digest().into(),
            event_type: event.event_type().into(),
            event_created,
        },
        effect,
    }))
}

#[derive(Clone, Copy, Debug)]
pub struct CustomerRequest<'a> {
    pub user_id: &'a str,
    pub email: &'a str,
    pub idempotency_key: &'a str,
}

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
pub struct PortalRequest<'a> {
    pub customer_id: &'a str,
    pub return_url: &'a str,
}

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
pub struct CheckoutRequest<'a> {
    pub customer_id: &'a str,
    pub user_id: &'a str,
    pub price_id: &'a str,
    pub currency: &'a str,
    pub trial_days: Option<u16>,
    pub success_url: &'a str,
    pub cancel_url: &'a str,
    pub idempotency_key: &'a str,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomerAction {
    BetaBypass,
    UseExisting(String),
    Create(Request),
}

pub fn plan_customer(
    beta_access: bool,
    existing_customer_id: Option<&str>,
    create: CustomerRequest<'_>,
) -> Result<CustomerAction, Error> {
    if beta_access {
        return Ok(CustomerAction::BetaBypass);
    }
    if let Some(id) = existing_customer_id {
        if !prefixed_id(id, "cus_") {
            return Err(Error::InvalidInput);
        }
        return Ok(CustomerAction::UseExisting(id.into()));
    }
    Ok(CustomerAction::Create(customer_request(create)?))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Open,
    Complete,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckoutSessionFact {
    pub session_id: String,
    pub status: SessionStatus,
    pub url: Option<String>,
    pub subscription_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckoutAttempt {
    pub request_id: String,
    pub created_at: i64,
    pub canonical_request: Request,
    pub provider_session: Option<CheckoutSessionFact>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteHistory {
    items: Vec<SubscriptionFact>,
}

impl CompleteHistory {
    /// Accepts the host's complete, all-status provider-customer history attestation.
    /// This checks supplied structure, not transport or provenance; see the
    /// [host preconditions](../../../docs/SUBSCRIPTION-PAYMENTS.md#complete-history-host-attestation).
    pub fn after_last_page(
        items: Vec<SubscriptionFact>,
        pages_fetched: usize,
        has_more: bool,
    ) -> Result<Self, Error> {
        if pages_fetched == 0 || has_more {
            return Err(Error::IncompleteHistory);
        }
        for item in &items {
            validate_fact(item)?;
        }
        Ok(Self { items })
    }

    pub fn items(&self) -> &[SubscriptionFact] {
        &self.items
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckoutAction {
    BetaBypass,
    Recover(SubscriptionFact),
    ReuseOpen { session_id: String, url: String },
    AwaitConfirmation,
    SendSameRequest(Request),
    ReconcileOldAttempt,
    PersistAndSend(Request),
}

pub struct CheckoutPlan<'a> {
    pub beta_access: bool,
    pub local: Option<&'a SubscriptionFact>,
    pub history: Option<&'a CompleteHistory>,
    pub attempt: Option<&'a CheckoutAttempt>,
    pub now: i64,
    pub new_request: CheckoutRequest<'a>,
    pub configured_trial_days: Option<u16>,
}

/// Plans checkout without granting access. `history` must represent every page
/// before an empty history or trial eligibility can be inferred.
pub fn plan_checkout(input: CheckoutPlan<'_>) -> Result<CheckoutAction, Error> {
    if input.beta_access {
        return Ok(CheckoutAction::BetaBypass);
    }
    if !valid_time(input.now) {
        return Err(Error::InvalidInput);
    }
    if let Some(local) = input.local {
        validate_fact(local)?;
        if !local.status.terminal() {
            return Ok(CheckoutAction::Recover(local.clone()));
        }
    }
    let history = input.history.ok_or(Error::IncompleteHistory)?;
    if let Some(ongoing) = history.items().iter().find(|item| !item.status.terminal()) {
        return Ok(CheckoutAction::Recover(ongoing.clone()));
    }

    if let Some(attempt) = input.attempt {
        validate_attempt(attempt)?;
        match &attempt.provider_session {
            Some(session) if session.status == SessionStatus::Open => {
                let url = session.url.clone().ok_or(Error::InvalidProviderFact)?;
                return Ok(CheckoutAction::ReuseOpen {
                    session_id: session.session_id.clone(),
                    url,
                });
            }
            Some(session) if session.status == SessionStatus::Complete => {
                let finished_subscription = input.local.is_some_and(|local| {
                    local.status.terminal()
                        && session.subscription_id.as_deref()
                            == Some(local.subscription_id.as_str())
                });
                if !finished_subscription {
                    return Ok(CheckoutAction::AwaitConfirmation);
                }
            }
            Some(session) if session.status == SessionStatus::Expired => {}
            Some(_) => return Err(Error::InvalidProviderFact),
            None => {
                let age = input
                    .now
                    .checked_sub(attempt.created_at)
                    .filter(|age| *age >= 0)
                    .ok_or(Error::InvalidInput)?;
                return if age < OLD_ATTEMPT_RECONCILIATION_SECONDS {
                    Ok(CheckoutAction::SendSameRequest(
                        attempt.canonical_request.clone(),
                    ))
                } else {
                    Ok(CheckoutAction::ReconcileOldAttempt)
                };
            }
        }
    }

    let used_trial = input.local.is_some_and(SubscriptionFact::used_trial)
        || history.items().iter().any(SubscriptionFact::used_trial);
    let mut request = input.new_request;
    request.trial_days = if used_trial {
        None
    } else {
        input.configured_trial_days
    };
    Ok(CheckoutAction::PersistAndSend(checkout_request(request)?))
}

fn parse_fact(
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

fn validate_fact(fact: &SubscriptionFact) -> Result<(), Error> {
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

fn validate_attempt(attempt: &CheckoutAttempt) -> Result<(), Error> {
    if !provider_id(&attempt.request_id)
        || !valid_time(attempt.created_at)
        || attempt.canonical_request.version != VERSION
        || attempt.canonical_request.method != "POST"
        || attempt.canonical_request.path != "/v1/checkout/sessions"
        || attempt.canonical_request.idempotency_key.as_deref() != Some(&attempt.request_id)
    {
        return Err(Error::InvalidInput);
    }
    if let Some(session) = &attempt.provider_session
        && (!prefixed_id(&session.session_id, "cs_")
            || session
                .subscription_id
                .as_deref()
                .is_some_and(|id| !prefixed_id(id, "sub_")))
    {
        return Err(Error::InvalidProviderFact);
    }
    Ok(())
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

fn provider_id(value: &str) -> bool {
    stripe_protocol::identifier(value)
}

fn prefixed_id(value: &str, prefix: &str) -> bool {
    value.starts_with(prefix) && provider_id(value)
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

fn valid_time(value: i64) -> bool {
    (0..=MAX_EPOCH_SECONDS).contains(&value)
}

fn optional_time(value: Option<&Value>) -> Result<Option<i64>, Error> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .filter(|value| valid_time(*value))
            .map(Some)
            .ok_or(Error::InvalidProviderFact),
    }
}

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::InvalidProviderFact)
}

fn number(value: &Value, key: &str) -> Result<i64, Error> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or(Error::InvalidProviderFact)
}

fn id(value: &Value, key: &str, prefix: &str) -> Result<String, Error> {
    let id = value
        .get(key)
        .and_then(|value| {
            value
                .as_str()
                .or_else(|| value.get("id").and_then(Value::as_str))
        })
        .filter(|value| prefixed_id(value, prefix))
        .ok_or(Error::InvalidProviderFact)?;
    Ok(id.into())
}
