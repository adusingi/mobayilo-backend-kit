//! Statement builders: one batch per verified event or lookup.

use super::statements::{
    APPLY_SESSION, FLAG_PAYMENT, FLAG_SESSION_MISMATCH, INSERT_PURCHASE, MARK_UNSUPPORTED,
    RECORD_LEDGER, RECORD_RECEIPT, RECORD_REFUND_FAILURE, SELECT_BALANCE, SETTLE, UPSERT_DISPUTE,
    UPSERT_REFUND,
};
use crate::purchase::valid_time;
use crate::{Error, PurchaseRecord};
use stripe_protocol::sql::{Statement, Value};
use stripe_protocol::{
    ChargeChange, ChargeFact, Ignored, SessionFact, SessionLookup, SessionState, TopupFact,
    VerifiedTopupEvent,
};

/// The statements of one event, to run as ONE atomic unit: one D1
/// `batch()`, or one SQLite transaction, in order and with no branch.
///
/// When it commits, answer Stripe 2xx; when it fails, answer 5xx (Stripe
/// retries; a repeated batch is harmless). The last statement, when it is
/// [`RECORD_LEDGER`](super::RECORD_LEDGER), returns the ledger entry this
/// batch made, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub(super) statements: Vec<Statement>,
}

impl Batch {
    /// The statements, in order.
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }

    /// The statements, owned.
    pub fn into_statements(self) -> Vec<Statement> {
        self.statements
    }
}

/// What to do with one verified webhook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Not for this application: answer 2xx and store nothing.
    Ignore(Ignored),
    /// Run this batch, then answer 2xx (5xx if storage fails).
    Store(Batch),
}

/// The plan for a verified webhook. `now` is the host's Unix time.
pub fn plan_event(event: &VerifiedTopupEvent, now: i64) -> Result<Plan, Error> {
    valid_time(now)?;
    let receipt = |purchase: Option<&str>, payment: Option<&str>| {
        receipt(
            event.id(),
            event.digest(),
            event.event_type(),
            purchase,
            payment,
            now,
        )
    };
    Ok(match event.fact() {
        TopupFact::Ignored(reason) => Plan::Ignore(*reason),
        TopupFact::Session(fact) => Plan::Store(session_batch(
            receipt(Some(&fact.purchase_id), fact.payment_id.as_deref()),
            fact,
            event.id(),
            now,
        )),
        TopupFact::Charge(fact) => Plan::Store(charge_batch(
            receipt(None, Some(&fact.payment_id)),
            fact,
            event.id(),
            now,
        )),
    })
}

/// The batch for the host's own authenticated session lookup (also the
/// answer to the creation request: it binds the session id).
pub fn plan_lookup(lookup: &SessionLookup, now: i64) -> Result<Batch, Error> {
    valid_time(now)?;
    let fact = lookup.fact();
    let receipt = receipt(
        lookup.id(),
        lookup.digest(),
        "lookup.checkout.session",
        Some(&fact.purchase_id),
        fact.payment_id.as_deref(),
        now,
    );
    Ok(session_batch(receipt, fact, lookup.id(), now))
}

fn receipt(
    id: &str,
    digest: &str,
    kind: &str,
    purchase: Option<&str>,
    payment: Option<&str>,
    now: i64,
) -> Statement {
    Statement::new(
        RECORD_RECEIPT,
        vec![
            id.into(),
            digest.into(),
            kind.into(),
            Value::optional(purchase),
            Value::optional(payment),
            now.into(),
        ],
    )
}

pub(super) fn settle(
    purchase: Option<&str>,
    payment: Option<&str>,
    cause: &str,
    now: i64,
) -> [Statement; 2] {
    let selector = [Value::optional(purchase), Value::optional(payment)];
    let mut ledger = selector.to_vec();
    ledger.extend([cause.into(), now.into()]);
    [
        Statement::new(SETTLE, selector.to_vec()),
        Statement::new(RECORD_LEDGER, ledger),
    ]
}

fn session_batch(receipt: Statement, fact: &SessionFact, cause: &str, now: i64) -> Batch {
    let state = match fact.state {
        SessionState::Paid => "paid",
        SessionState::Pending => "pending",
        SessionState::Failed => "failed",
        SessionState::Expired => "expired",
    };
    let matching = vec![
        fact.purchase_id.as_str().into(),
        fact.target_id.as_str().into(),
        Value::optional(fact.customer_id.as_deref()),
        fact.amount_minor.into(),
        fact.currency.as_str().into(),
        Value::flag(fact.livemode),
        fact.session_id.as_str().into(),
        Value::optional(fact.payment_id.as_deref()),
        state.into(),
    ];
    let mut apply = matching.clone();
    apply.push(now.into());
    let mut statements = vec![
        receipt,
        Statement::new(FLAG_SESSION_MISMATCH, matching),
        Statement::new(APPLY_SESSION, apply),
    ];
    statements.extend(settle(Some(&fact.purchase_id), None, cause, now));
    Batch { statements }
}

fn charge_batch(receipt: Statement, fact: &ChargeFact, cause: &str, now: i64) -> Batch {
    let payment = fact.payment_id.as_str();
    let flag = || Statement::new(FLAG_PAYMENT, vec![payment.into()]);
    let mut statements = vec![receipt];
    match &fact.change {
        ChargeChange::Refunded {
            currency,
            charged_minor,
            refunded_minor,
        } => statements.push(Statement::new(
            UPSERT_REFUND,
            vec![
                payment.into(),
                Value::flag(fact.livemode),
                currency.as_str().into(),
                (*charged_minor).into(),
                (*refunded_minor).into(),
                now.into(),
            ],
        )),
        ChargeChange::Dispute {
            dispute_id,
            currency,
            amount_minor,
            status,
        } => statements.extend([
            Statement::new(
                UPSERT_DISPUTE,
                vec![
                    dispute_id.as_str().into(),
                    payment.into(),
                    currency.as_str().into(),
                    (*amount_minor).into(),
                    status.as_str().into(),
                    now.into(),
                ],
            ),
            flag(),
        ]),
        ChargeChange::RefundFailed {
            refund_id,
            currency,
            amount_minor,
        } => {
            statements.extend([
                Statement::new(
                    RECORD_REFUND_FAILURE,
                    vec![
                        refund_id.as_str().into(),
                        payment.into(),
                        currency.as_str().into(),
                        (*amount_minor).into(),
                        now.into(),
                    ],
                ),
                flag(),
            ]);
            return Batch { statements };
        }
        ChargeChange::Unsupported => statements.extend([
            Statement::new(
                MARK_UNSUPPORTED,
                vec![payment.into(), Value::flag(fact.livemode), now.into()],
            ),
            flag(),
        ]),
        ChargeChange::UnsupportedDispute { dispute_id } => {
            // Stored as open (the safe side), named by its event when it
            // has no id; a readable event or an operator closes it (P-L3).
            let dispute_id = dispute_id
                .clone()
                .unwrap_or_else(|| format!("unknown_{cause}"));
            statements.extend([
                Statement::new(
                    MARK_UNSUPPORTED,
                    vec![payment.into(), Value::flag(fact.livemode), now.into()],
                ),
                Statement::new(
                    UPSERT_DISPUTE,
                    vec![
                        Value::Text(dispute_id),
                        payment.into(),
                        Value::Null,
                        Value::Null,
                        "open".into(),
                        now.into(),
                    ],
                ),
                flag(),
            ]);
        }
    }
    statements.extend(settle(None, Some(payment), cause, now));
    Batch { statements }
}

/// [`INSERT_PURCHASE`](super::INSERT_PURCHASE) for a row from
/// [`crate::prepare_purchase`]. Commit it before the request is sent.
pub fn insert_purchase(record: &PurchaseRecord) -> Statement {
    Statement::new(
        INSERT_PURCHASE,
        vec![
            record.purchase_id.as_str().into(),
            record.target_id.as_str().into(),
            Value::optional(record.customer_id.as_deref()),
            record.product_code.as_str().into(),
            record.credit_units.into(),
            record.amount_minor.into(),
            record.currency.as_str().into(),
            Value::flag(record.livemode),
            record.idempotency_key.as_str().into(),
            record.canonical_request.body.as_str().into(),
            record.created_at.into(),
        ],
    )
}

/// [`SELECT_BALANCE`](super::SELECT_BALANCE) with its parameters.
pub fn select_balance(target_id: &str, product_code: &str) -> Statement {
    Statement::new(SELECT_BALANCE, vec![target_id.into(), product_code.into()])
}
