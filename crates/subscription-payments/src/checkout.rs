//! Planning of the customer and Checkout steps, without granting access.

use crate::fields::{prefixed_id, provider_id, valid_time};
use crate::requests::{checkout_key, checkout_request, customer_request};
use crate::{
    CheckoutRequest, CustomerRequest, Error, OLD_ATTEMPT_RECONCILIATION_SECONDS, Status,
    StoredSubscription, SubscriptionFact, SubscriptionPage, VERSION,
};
use stripe_protocol::Request;

#[derive(Clone, Debug, PartialEq, Eq)]
/// What to do about the Stripe customer before Checkout.
pub enum CustomerAction {
    /// The user has beta access; no customer and no payment are needed.
    BetaBypass,
    /// Use this existing customer id.
    UseExisting(String),
    /// Send this request to create the customer.
    Create(Request),
}

/// Chooses the customer step: beta bypass, the existing `cus_` id, or a new
/// customer request.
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
/// Status of a subscription Checkout Session.
pub enum SessionStatus {
    /// The session can still be completed.
    Open,
    /// The session was completed.
    Complete,
    /// The session expired.
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// The provider's answer for a stored Checkout attempt.
pub struct CheckoutSessionFact {
    /// The Checkout Session id (`cs_...`).
    pub session_id: String,
    /// The session status.
    pub status: SessionStatus,
    /// The hosted page URL; required while the session is open.
    pub url: Option<String>,
    /// The subscription created by the session, if any.
    pub subscription_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A Checkout request that the host persisted before sending it.
pub struct CheckoutAttempt {
    /// The attempt id (`attempt_id` of its [`CheckoutRequest`]); the
    /// request's idempotency key is `{application}_checkout_{request_id}`.
    pub request_id: String,
    /// When the attempt was created, in Unix seconds.
    pub created_at: i64,
    /// The exact request to resend.
    pub canonical_request: Request,
    /// The provider's answer, once known.
    pub provider_session: Option<CheckoutSessionFact>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Every subscription of one customer, in all statuses and from all pages.
pub struct CompleteHistory {
    items: Vec<SubscriptionFact>,
}

impl CompleteHistory {
    /// Accepts the host's complete, all-status history of `customer_id`.
    /// This checks supplied structure, not transport or provenance: the host
    /// attests that it fetched every page of the customer's subscriptions in
    /// all statuses, and `has_more` was false on the last page. Every item
    /// must belong to `customer_id` (finding L5).
    pub fn after_last_page(
        customer_id: &str,
        items: Vec<SubscriptionFact>,
        pages_fetched: usize,
        has_more: bool,
    ) -> Result<Self, Error> {
        if pages_fetched == 0 || has_more {
            return Err(Error::IncompleteHistory);
        }
        if items.iter().any(|item| item.customer_id() != customer_id) {
            return Err(Error::InvalidProviderFact);
        }
        Ok(Self { items })
    }

    /// Joins the parsed pages of [`crate::subscription_list_request`], in
    /// order; the last page must have `has_more` false.
    pub fn from_pages(customer_id: &str, pages: &[SubscriptionPage]) -> Result<Self, Error> {
        let has_more = pages.last().is_none_or(SubscriptionPage::has_more);
        if pages[..pages.len().saturating_sub(1)]
            .iter()
            .any(|page| !page.has_more())
        {
            return Err(Error::IncompleteHistory);
        }
        let items = pages
            .iter()
            .flat_map(|page| page.items().to_vec())
            .collect();
        Self::after_last_page(customer_id, items, pages.len(), has_more)
    }

    /// The validated subscriptions.
    pub fn items(&self) -> &[SubscriptionFact] {
        &self.items
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// The single safe next step of [`plan_checkout`]. None of them grants access.
pub enum CheckoutAction {
    /// The user has beta access; no Checkout.
    BetaBypass,
    /// A non-terminal subscription exists; show or repair it instead of a new one.
    Recover {
        /// The subscription id.
        subscription_id: String,
        /// Its status.
        status: Status,
    },
    /// An open session exists; send the user to it.
    ReuseOpen {
        /// The open session id.
        session_id: String,
        /// Its hosted page URL.
        url: String,
    },
    /// The session completed; wait for the verified subscription.
    AwaitConfirmation,
    /// The stored attempt had no answer yet; resend it unchanged.
    SendSameRequest(Request),
    /// The stored attempt is too old to resend; look it up first.
    ReconcileOldAttempt,
    /// Persist this new request as an attempt, then send it.
    PersistAndSend(Request),
}

/// Inputs of [`plan_checkout`].
pub struct CheckoutPlan<'a> {
    /// True when the user has beta access.
    pub beta_access: bool,
    /// Every subscription stored locally for the user
    /// ([`crate::sql::SELECT_USER_SUBSCRIPTIONS`]).
    pub local: &'a [StoredSubscription],
    /// True when the host's own records say this user (not only this
    /// customer) already had a trial, for example under an earlier customer.
    pub trial_used_by_user: bool,
    /// The complete provider history; required unless beta or a local
    /// non-terminal subscription decides first.
    pub history: Option<&'a CompleteHistory>,
    /// The last persisted Checkout attempt, if any.
    pub attempt: Option<&'a CheckoutAttempt>,
    /// Current time in Unix seconds.
    pub now: i64,
    /// The request to build if a new Checkout is needed; its `trial_days` is
    /// replaced by the trial decision. Its `attempt_id` must be new: equal to
    /// the stored attempt's id is an error (finding L4).
    pub new_request: CheckoutRequest<'a>,
    /// Trial length to offer to a customer who never had a trial.
    pub configured_trial_days: Option<u16>,
}

/// Plans checkout without granting access. `history` must represent every page
/// before an empty history or trial eligibility can be inferred. A trial is
/// offered only if the user, every local row and the whole history never had
/// one.
pub fn plan_checkout(input: CheckoutPlan<'_>) -> Result<CheckoutAction, Error> {
    if input.beta_access {
        return Ok(CheckoutAction::BetaBypass);
    }
    if !valid_time(input.now) {
        return Err(Error::InvalidInput);
    }
    if let Some(local) = input.local.iter().find(|local| !local.status.terminal()) {
        return Ok(CheckoutAction::Recover {
            subscription_id: local.subscription_id.clone(),
            status: local.status,
        });
    }
    let history = input.history.ok_or(Error::IncompleteHistory)?;
    if let Some(ongoing) = history
        .items()
        .iter()
        .find(|item| !item.status().terminal())
    {
        return Ok(CheckoutAction::Recover {
            subscription_id: ongoing.subscription_id().into(),
            status: ongoing.status(),
        });
    }

    if let Some(attempt) = input.attempt {
        validate_attempt(attempt, input.new_request)?;
        match &attempt.provider_session {
            Some(session) if session.status == SessionStatus::Open => {
                let url = session.url.clone().ok_or(Error::InvalidProviderFact)?;
                return Ok(CheckoutAction::ReuseOpen {
                    session_id: session.session_id.clone(),
                    url,
                });
            }
            Some(session) if session.status == SessionStatus::Complete => {
                let finished_subscription = input.local.iter().any(|local| {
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

    if input
        .attempt
        .is_some_and(|attempt| attempt.request_id == input.new_request.attempt_id)
    {
        return Err(Error::InvalidInput);
    }
    let used_trial = input.trial_used_by_user
        || input.local.iter().any(|local| local.trial_used)
        || history.items().iter().any(SubscriptionFact::used_trial);
    let mut request = input.new_request;
    request.trial_days = if used_trial {
        None
    } else {
        input.configured_trial_days
    };
    Ok(CheckoutAction::PersistAndSend(checkout_request(request)?))
}

fn validate_attempt(attempt: &CheckoutAttempt, new: CheckoutRequest<'_>) -> Result<(), Error> {
    let key = checkout_key(CheckoutRequest {
        attempt_id: &attempt.request_id,
        ..new
    })?;
    if !provider_id(&attempt.request_id)
        || !valid_time(attempt.created_at)
        || attempt.canonical_request.version != VERSION
        || attempt.canonical_request.method != "POST"
        || attempt.canonical_request.path != "/v1/checkout/sessions"
        || attempt.canonical_request.idempotency_key.as_deref() != Some(key.as_str())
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
