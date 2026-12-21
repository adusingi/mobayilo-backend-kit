//! Durable, provider-neutral lifecycle contracts for one-time top-ups.
//!
//! The host owns authentication, account mapping, IDs, clocks, persistence,
//! transport, product prices and grants, secrets, and refund policy. This
//! module prepares the canonical Checkout request, controls safe retry, binds
//! verified provider facts, and presents one atomic adapter operation.

use std::collections::BTreeMap;
use stripe_protocol::{
    Checkout, IDEMPOTENCY_WINDOW_SECONDS, Ownership, Request, ReturnOrigin, SessionState,
    SupportedVersion, TopupFact, VerifiedTopupEvent,
};

/// Do not send a creation retry during the final part of the provider's
/// documented minimum idempotency retention window.
pub const RETRY_MARGIN_SECONDS: i64 = 30;
pub const SAFE_RETRY_SECONDS: i64 = IDEMPOTENCY_WINDOW_SECONDS - RETRY_MARGIN_SECONDS;
/// Upper bound used to reject overflowing or nonsensical host timestamps.
pub const MAX_EPOCH_SECONDS: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    InvalidTime,
    InvalidCanonicalRequest,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}

impl From<stripe_protocol::Error> for Error {
    fn from(_: stripe_protocol::Error) -> Self {
        Self::InvalidInput
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurchaseState {
    Pending,
    ReconciliationRequired,
    Paid,
    Failed,
    Expired,
}

/// Exact durable row required before any Checkout request is sent.
///
/// `product_code` is opaque to this module. The application adapter maps it to
/// calling-credit units or event-pack units inside its atomic transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseRecord {
    pub purchase_id: String,
    pub target_id: String,
    pub customer_id: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub product_code: String,
    pub created_at: i64,
    pub idempotency_key: String,
    pub canonical_request: Request,
    pub livemode: bool,
    pub state: PurchaseState,
    pub session_id: Option<String>,
    pub payment_id: Option<String>,
}

pub struct PreparePurchase<'a> {
    pub purchase_id: &'a str,
    pub target_id: &'a str,
    pub customer_id: Option<&'a str>,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub product_code: &'a str,
    pub product_name: &'a str,
    pub created_at: i64,
    pub idempotency_key: &'a str,
    pub livemode: bool,
    pub origin: ReturnOrigin<'a>,
    pub success_path: &'a str,
    pub cancel_path: &'a str,
    pub ownership: Ownership<'a>,
    pub metadata: BTreeMap<String, String>,
}

/// Constructs the record the host must durably commit before transport.
pub fn prepare_purchase(input: PreparePurchase<'_>) -> Result<PurchaseRecord, Error> {
    valid_time(input.created_at)?;
    if !stripe_protocol::identifier(input.product_code) {
        return Err(Error::InvalidInput);
    }
    let request = stripe_protocol::checkout_request(Checkout {
        idempotency_key: input.idempotency_key,
        purchase_id: input.purchase_id,
        target_id: input.target_id,
        customer_id: input.customer_id,
        amount_minor: input.amount_minor,
        currency: input.currency,
        product_name: input.product_name,
        origin: input.origin,
        success_path: input.success_path,
        cancel_path: input.cancel_path,
        ownership: input.ownership,
        metadata: input.metadata,
    })?;
    Ok(PurchaseRecord {
        purchase_id: input.purchase_id.into(),
        target_id: input.target_id.into(),
        customer_id: input.customer_id.map(Into::into),
        amount_minor: input.amount_minor,
        currency: input.currency.into(),
        product_code: input.product_code.into(),
        created_at: input.created_at,
        idempotency_key: input.idempotency_key.into(),
        canonical_request: request,
        livemode: input.livemode,
        state: PurchaseState::Pending,
        session_id: None,
        payment_id: None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckoutAction<'a> {
    /// Send this exact persisted request. A lost response yields this same value
    /// only while the idempotency key is inside the safe retry interval.
    SendSameRequest(&'a Request),
    AwaitVerifiedEvidence,
    Reconcile,
    Complete,
    Closed,
}

/// Selects the only safe next action. It never creates a replacement purchase.
pub fn checkout_action(purchase: &PurchaseRecord, now: i64) -> Result<CheckoutAction<'_>, Error> {
    validate_record(purchase)?;
    valid_time(now)?;
    let age = now
        .checked_sub(purchase.created_at)
        .filter(|age| *age >= 0)
        .ok_or(Error::InvalidTime)?;
    Ok(match purchase.state {
        PurchaseState::Paid => CheckoutAction::Complete,
        PurchaseState::Failed | PurchaseState::Expired => CheckoutAction::Closed,
        PurchaseState::ReconciliationRequired => CheckoutAction::Reconcile,
        PurchaseState::Pending if purchase.session_id.is_some() => {
            CheckoutAction::AwaitVerifiedEvidence
        }
        PurchaseState::Pending if age >= SAFE_RETRY_SECONDS => CheckoutAction::Reconcile,
        PurchaseState::Pending => CheckoutAction::SendSameRequest(&purchase.canonical_request),
    })
}

fn valid_time(value: i64) -> Result<(), Error> {
    if (0..=MAX_EPOCH_SECONDS).contains(&value) {
        Ok(())
    } else {
        Err(Error::InvalidTime)
    }
}

fn validate_record(purchase: &PurchaseRecord) -> Result<(), Error> {
    valid_time(purchase.created_at)?;
    let request = &purchase.canonical_request;
    if !stripe_protocol::identifier(&purchase.purchase_id)
        || !stripe_protocol::identifier(&purchase.target_id)
        || purchase
            .customer_id
            .as_deref()
            .is_some_and(|value| !stripe_protocol::identifier(value))
        || purchase.amount_minor <= 0
        || purchase.currency.len() != 3
        || !purchase
            .currency
            .bytes()
            .all(|byte| byte.is_ascii_lowercase())
        || !stripe_protocol::identifier(&purchase.product_code)
        || !stripe_protocol::identifier(&purchase.idempotency_key)
        || request.method != "POST"
        || request.path != "/v1/checkout/sessions"
        || request.body.is_empty()
        || request.idempotency_key.as_deref() != Some(&purchase.idempotency_key)
        || request.version != SupportedVersion::Checkout2024_06_20
        || purchase
            .session_id
            .as_deref()
            .is_some_and(|value| !stripe_protocol::identifier(value))
        || purchase
            .payment_id
            .as_deref()
            .is_some_and(|value| !stripe_protocol::identifier(value))
    {
        return Err(Error::InvalidCanonicalRequest);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub id: String,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EconomicClaim {
    pub purchase_id: String,
    pub session_id: Option<String>,
    pub payment_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordReason {
    ForeignOrUnrelated,
    UnknownPurchase,
    AlreadyPaid,
    TerminalPurchase,
    PreservePaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    Purchase,
    Target,
    Customer,
    Amount,
    Currency,
    Mode,
    Session,
    Payment,
    MissingPayment,
}

/// Effect that a durable adapter applies together with receipt and economic
/// claims. Refunds are notices only; the application chooses reversal policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Credit { product_code: String },
    MarkPending,
    MarkFailed,
    MarkExpired,
    RefundNotice { refunded_minor: i64, full: bool },
    RecordOnly(RecordReason),
    Reject(Mismatch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtomicDecision {
    pub receipt: Receipt,
    pub claim: Option<EconomicClaim>,
    pub effect: Effect,
}

impl AtomicDecision {
    pub fn grants_credit(&self) -> bool {
        matches!(self.effect, Effect::Credit { .. })
    }
}

/// Binds verified facts to a durable purchase. It does not deduplicate in
/// process; every returned decision must cross [`AtomicStore::apply_atomic`].
pub fn decide(
    purchase: Option<&PurchaseRecord>,
    event: &VerifiedTopupEvent,
) -> Result<AtomicDecision, Error> {
    if let Some(purchase) = purchase {
        validate_record(purchase)?;
    }
    let receipt = Receipt {
        id: event.id().into(),
        digest: event.digest().into(),
    };
    match event.fact() {
        TopupFact::Ignored => Ok(AtomicDecision {
            receipt,
            claim: None,
            effect: Effect::RecordOnly(RecordReason::ForeignOrUnrelated),
        }),
        TopupFact::Session(fact) => {
            let Some(purchase) = purchase else {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::RecordOnly(RecordReason::UnknownPurchase),
                });
            };
            let mismatch = if fact.purchase_id != purchase.purchase_id {
                Some(Mismatch::Purchase)
            } else if fact.target_id != purchase.target_id {
                Some(Mismatch::Target)
            } else if fact.customer_id != purchase.customer_id {
                Some(Mismatch::Customer)
            } else if fact.amount_minor != purchase.amount_minor {
                Some(Mismatch::Amount)
            } else if fact.currency != purchase.currency {
                Some(Mismatch::Currency)
            } else if fact.livemode != purchase.livemode {
                Some(Mismatch::Mode)
            } else if purchase
                .session_id
                .as_deref()
                .is_some_and(|value| value != fact.session_id)
            {
                Some(Mismatch::Session)
            } else if purchase
                .payment_id
                .as_deref()
                .is_some_and(|value| fact.payment_id.as_deref() != Some(value))
            {
                Some(Mismatch::Payment)
            } else if fact.state == SessionState::Paid && fact.payment_id.is_none() {
                Some(Mismatch::MissingPayment)
            } else {
                None
            };
            if let Some(mismatch) = mismatch {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::Reject(mismatch),
                });
            }
            let claim = Some(EconomicClaim {
                purchase_id: purchase.purchase_id.clone(),
                session_id: Some(fact.session_id.clone()),
                payment_id: fact.payment_id.clone(),
            });
            let effect = match (purchase.state, fact.state) {
                (
                    PurchaseState::Paid,
                    SessionState::Pending | SessionState::Failed | SessionState::Expired,
                ) => Effect::RecordOnly(RecordReason::PreservePaid),
                (PurchaseState::Paid, SessionState::Paid) => {
                    Effect::RecordOnly(RecordReason::AlreadyPaid)
                }
                (PurchaseState::Failed | PurchaseState::Expired, _) => {
                    Effect::RecordOnly(RecordReason::TerminalPurchase)
                }
                (_, SessionState::Paid) => Effect::Credit {
                    product_code: purchase.product_code.clone(),
                },
                (_, SessionState::Pending) => Effect::MarkPending,
                (_, SessionState::Failed) => Effect::MarkFailed,
                (_, SessionState::Expired) => Effect::MarkExpired,
            };
            Ok(AtomicDecision {
                receipt,
                claim,
                effect,
            })
        }
        TopupFact::Refund(fact) => {
            let Some(purchase) = purchase else {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::RecordOnly(RecordReason::UnknownPurchase),
                });
            };
            let mismatch = if purchase.payment_id.as_deref() != Some(&fact.payment_id) {
                Some(Mismatch::Payment)
            } else if purchase.amount_minor != fact.charged_minor {
                Some(Mismatch::Amount)
            } else if purchase.currency != fact.currency {
                Some(Mismatch::Currency)
            } else if purchase.livemode != fact.livemode {
                Some(Mismatch::Mode)
            } else {
                None
            };
            if let Some(mismatch) = mismatch {
                return Ok(AtomicDecision {
                    receipt,
                    claim: None,
                    effect: Effect::Reject(mismatch),
                });
            }
            Ok(AtomicDecision {
                receipt,
                claim: Some(EconomicClaim {
                    purchase_id: purchase.purchase_id.clone(),
                    session_id: purchase.session_id.clone(),
                    payment_id: Some(fact.payment_id.clone()),
                }),
                effect: Effect::RefundNotice {
                    refunded_minor: fact.refunded_minor,
                    full: fact.refunded_minor == fact.charged_minor,
                },
            })
        }
    }
}

/// Application persistence seam. Implementations must perform all of the
/// following in one database transaction or equivalent atomic batch:
///
/// - insert the receipt ID and digest, treating same-ID/different-digest as a conflict;
/// - claim session and payment IDs uniquely for the purchase;
/// - transition the purchase without moving a paid purchase backwards; and
/// - apply `grant` at most once for the purchase when the effect is `Credit`.
///
/// A preflight duplicate query followed by a separate credit write does not
/// satisfy this interface.
pub trait AtomicStore<G> {
    type Error;
    type Outcome;

    fn apply_atomic(
        &mut self,
        decision: &AtomicDecision,
        grant: Option<&G>,
    ) -> Result<Self::Outcome, Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApplyError<E> {
    GrantMismatch,
    Store(E),
}

/// Enforces that application-owned grant data accompanies only credit effects,
/// then crosses the durable adapter seam exactly once.
pub fn apply_atomically<S, G>(
    store: &mut S,
    decision: &AtomicDecision,
    grant: Option<&G>,
) -> Result<S::Outcome, ApplyError<S::Error>>
where
    S: AtomicStore<G>,
{
    if decision.grants_credit() != grant.is_some() {
        return Err(ApplyError::GrantMismatch);
    }
    store
        .apply_atomic(decision, grant)
        .map_err(ApplyError::Store)
}
