//! The durable purchase row and the safe next Checkout action.

use crate::{Error, MAX_EPOCH_SECONDS, SAFE_RETRY_SECONDS};
use std::collections::BTreeMap;
use stripe_protocol::{Checkout, Ownership, Request, ReturnOrigin, SupportedVersion};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Lifecycle state of a durable purchase row.
pub enum PurchaseState {
    /// Created; no final verified payment fact yet.
    Pending,
    /// The host must look the session up before any further action.
    ReconciliationRequired,
    /// A verified paid fact was applied together with the credit.
    Paid,
    /// A verified fact says the payment failed.
    Failed,
    /// A verified fact says the session expired unpaid.
    Expired,
}

/// Exact durable row required before any Checkout request is sent.
///
/// `product_code` is opaque to this module. The application adapter maps it to
/// the units it grants inside its atomic transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseRecord {
    /// The host's purchase id.
    pub purchase_id: String,
    /// The host's account or target id (`client_reference_id`).
    pub target_id: String,
    /// The Stripe customer, if the host supplied one.
    pub customer_id: Option<String>,
    /// Price in minor units.
    pub amount_minor: i64,
    /// Lowercase ISO 4217 currency.
    pub currency: String,
    /// Opaque product code; the host maps it to what it grants.
    pub product_code: String,
    /// Creation time in Unix seconds; starts the safe retry interval.
    pub created_at: i64,
    /// Idempotency key of the creation request.
    pub idempotency_key: String,
    /// The exact request to send, and to resend on a lost response.
    pub canonical_request: Request,
    /// True for live mode; verified facts must match it.
    pub livemode: bool,
    /// Current state.
    pub state: PurchaseState,
    /// The Checkout Session once known; later facts must match it.
    pub session_id: Option<String>,
    /// The PaymentIntent once known; later facts and refunds must match it.
    pub payment_id: Option<String>,
}

/// Inputs of [`prepare_purchase`]. Field rules are those of
/// [`stripe_protocol::Checkout`].
pub struct PreparePurchase<'a> {
    /// The host's purchase id.
    pub purchase_id: &'a str,
    /// The host's account or target id.
    pub target_id: &'a str,
    /// An existing Stripe customer, if any.
    pub customer_id: Option<&'a str>,
    /// Price in minor units.
    pub amount_minor: i64,
    /// Lowercase ISO 4217 currency.
    pub currency: &'a str,
    /// Opaque product code; an [`identifier`](stripe_protocol::identifier).
    pub product_code: &'a str,
    /// Line item name shown on the Checkout page.
    pub product_name: &'a str,
    /// Creation time in Unix seconds.
    pub created_at: i64,
    /// Idempotency key of the creation request.
    pub idempotency_key: &'a str,
    /// True for live mode.
    pub livemode: bool,
    /// Trusted origin of the return URLs.
    pub origin: ReturnOrigin<'a>,
    /// Return path after payment.
    pub success_path: &'a str,
    /// Return path after cancel.
    pub cancel_path: &'a str,
    /// Ownership marker of this application.
    pub ownership: Ownership<'a>,
    /// Extra metadata.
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
/// The only safe next step for a purchase, from [`checkout_action`].
pub enum CheckoutAction<'a> {
    /// Send this exact persisted request. A lost response yields this same value
    /// only while the idempotency key is inside the safe retry interval.
    SendSameRequest(&'a Request),
    /// A session exists; wait for a verified webhook or lookup.
    AwaitVerifiedEvidence,
    /// Look the session up: the retry interval is over or the row asks for it.
    Reconcile,
    /// The purchase is paid; nothing to do.
    Complete,
    /// The purchase failed or expired; it is final.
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

pub(crate) fn validate_record(purchase: &PurchaseRecord) -> Result<(), Error> {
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
