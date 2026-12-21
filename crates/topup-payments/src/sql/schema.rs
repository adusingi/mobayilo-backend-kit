//! The schema of the storage contract.

/// The tables, indexes and the entitlement view, for a D1 migration or a
/// SQLite start-up. Run it once; every statement is `IF NOT EXISTS`.
///
/// - `topup_purchases`: one row per purchase, written by the host before
///   the Checkout request is sent. `granted_units` is what the ledger has
///   given for it; `settle_seq` and `last_delta` number the ledger entries.
/// - `topup_ledger`: the credit ledger. A balance is `SUM(units)` per target
///   and product. Each entry has a unique `(purchase_id, seq)`, so a repeated
///   batch adds nothing.
/// - `topup_charges`: refund state per PaymentIntent, also for payments that
///   no purchase has bound yet (a refund can arrive before the completion).
/// - `topup_disputes`: disputes per PaymentIntent; a closed state is final.
///   An unreadable dispute is stored as `open` with no currency and amount.
/// - `topup_refund_failures`: failed refunds, notices for the operator.
/// - `topup_receipts`: every stored event and lookup, for audit. Exactly-once
///   does not depend on it: the guards are on the purchase row.
/// - `topup_entitlements` (view): how many units a purchase must hold now.
///   Zero unless it is paid; zero while a dispute is open or lost, or when
///   the charge does not match the purchase; otherwise the units minus the
///   refunded share, rounded in favour of the merchant.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS topup_purchases (
    purchase_id TEXT PRIMARY KEY,
    target_id TEXT NOT NULL,
    customer_id TEXT,
    product_code TEXT NOT NULL,
    credit_units INTEGER NOT NULL CHECK(credit_units BETWEEN 1 AND 2147483647),
    amount_minor INTEGER NOT NULL CHECK(amount_minor BETWEEN 1 AND 2147483647),
    currency TEXT NOT NULL,
    livemode INTEGER NOT NULL CHECK(livemode IN (0, 1)),
    idempotency_key TEXT NOT NULL UNIQUE,
    request_body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('pending', 'reconcile', 'paid', 'failed', 'expired')),
    session_id TEXT UNIQUE,
    payment_id TEXT UNIQUE,
    paid_at INTEGER,
    granted_units INTEGER NOT NULL DEFAULT 0,
    settle_seq INTEGER NOT NULL DEFAULT 0,
    last_delta INTEGER NOT NULL DEFAULT 0,
    needs_review INTEGER NOT NULL DEFAULT 0 CHECK(needs_review IN (0, 1))
);
CREATE INDEX IF NOT EXISTS topup_purchases_review
    ON topup_purchases(needs_review) WHERE needs_review = 1;
CREATE TABLE IF NOT EXISTS topup_ledger (
    purchase_id TEXT NOT NULL REFERENCES topup_purchases(purchase_id),
    seq INTEGER NOT NULL,
    target_id TEXT NOT NULL,
    product_code TEXT NOT NULL,
    units INTEGER NOT NULL,
    cause_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY(purchase_id, seq)
);
CREATE INDEX IF NOT EXISTS topup_ledger_balance ON topup_ledger(target_id, product_code);
CREATE TABLE IF NOT EXISTS topup_charges (
    payment_id TEXT PRIMARY KEY,
    livemode INTEGER NOT NULL,
    currency TEXT,
    charged_minor INTEGER,
    refunded_minor INTEGER NOT NULL DEFAULT 0,
    unsupported INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS topup_disputes (
    dispute_id TEXT PRIMARY KEY,
    payment_id TEXT NOT NULL,
    currency TEXT,
    amount_minor INTEGER,
    status TEXT NOT NULL CHECK(status IN ('open', 'won', 'lost', 'inquiry_closed')),
    updated_at INTEGER NOT NULL,
    operator_closed INTEGER NOT NULL DEFAULT 0 CHECK(operator_closed IN (0, 1))
);
CREATE INDEX IF NOT EXISTS topup_disputes_payment ON topup_disputes(payment_id);
CREATE TABLE IF NOT EXISTS topup_refund_failures (
    refund_id TEXT PRIMARY KEY,
    payment_id TEXT NOT NULL,
    currency TEXT NOT NULL,
    amount_minor INTEGER NOT NULL,
    received_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS topup_receipts (
    receipt_id TEXT PRIMARY KEY,
    digest TEXT NOT NULL,
    event_type TEXT NOT NULL,
    purchase_id TEXT,
    payment_id TEXT,
    received_at INTEGER NOT NULL,
    digest_conflict INTEGER NOT NULL DEFAULT 0
);
CREATE VIEW IF NOT EXISTS topup_entitlements AS
SELECT p.purchase_id AS purchase_id,
    CASE
        WHEN p.state <> 'paid' OR p.payment_id IS NULL THEN 0
        WHEN EXISTS (SELECT 1 FROM topup_disputes AS d
            WHERE d.payment_id = p.payment_id AND d.status IN ('open', 'lost')) THEN 0
        WHEN c.payment_id IS NULL THEN p.credit_units
        WHEN c.unsupported <> 0 OR c.livemode <> p.livemode OR c.currency IS NULL
            OR c.currency <> p.currency OR c.charged_minor <> p.amount_minor
            OR c.refunded_minor > p.amount_minor THEN 0
        ELSE p.credit_units
            - (p.credit_units * c.refunded_minor + p.amount_minor - 1) / p.amount_minor
    END AS entitled
FROM topup_purchases AS p
LEFT JOIN topup_charges AS c ON c.payment_id = p.payment_id;
"#;
