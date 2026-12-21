//! The statements of the storage contract, as documented constants.

/// The conditions under which a session fact belongs to the purchase row:
/// every economic field of the row equals the fact, the session and the
/// PaymentIntent are the ones already bound (or none is bound yet), a paid
/// fact has a PaymentIntent, and no other purchase holds the session or
/// the PaymentIntent. Parameters `?1` to `?9` as in [`APPLY_SESSION`].
macro_rules! session_matches {
    () => {
        "target_id = ?2 \
AND coalesce(customer_id, '') = coalesce(?3, '') \
AND amount_minor = ?4 AND currency = ?5 AND livemode = ?6 \
AND (session_id IS NULL OR session_id = ?7) \
AND (?8 IS NULL OR payment_id IS NULL OR payment_id = ?8) \
AND (?9 <> 'paid' OR ?8 IS NOT NULL) \
AND NOT EXISTS (SELECT 1 FROM topup_purchases AS other \
WHERE other.purchase_id <> ?1 AND (other.session_id = ?7 OR other.payment_id = ?8))"
    };
}

/// Stores the purchase before the Checkout request is sent. `?1` purchase
/// id, `?2` target id, `?3` customer id or NULL, `?4` product code, `?5`
/// credit units, `?6` amount, `?7` currency, `?8` livemode (0 or 1), `?9`
/// idempotency key, `?10` request body, `?11` created at.
pub const INSERT_PURCHASE: &str = "INSERT INTO topup_purchases \
(purchase_id, target_id, customer_id, product_code, credit_units, amount_minor, currency, \
livemode, idempotency_key, request_body, created_at, state) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pending')";

/// Loads a purchase for [`crate::checkout_action`]; it authorizes nothing.
/// `?1` purchase id.
pub const SELECT_PURCHASE: &str = "SELECT purchase_id, target_id, customer_id, product_code, \
credit_units, amount_minor, currency, livemode, idempotency_key, request_body, created_at, \
state, session_id, payment_id, granted_units, needs_review \
FROM topup_purchases WHERE purchase_id = ?1";

/// Step 1 of every batch: the receipt, for audit. A second delivery of the
/// same event changes nothing; the same id with another body sets
/// `digest_conflict`. `?1` receipt id, `?2` digest, `?3` event type, `?4`
/// purchase id or NULL, `?5` payment id or NULL, `?6` now.
pub const RECORD_RECEIPT: &str = "INSERT INTO topup_receipts \
(receipt_id, digest, event_type, purchase_id, payment_id, received_at) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
ON CONFLICT(receipt_id) DO UPDATE SET digest_conflict = 1 \
WHERE topup_receipts.digest <> excluded.digest";

/// Session batch, step 2: flags the row for review when the fact names the
/// purchase but contradicts it (an unknown result counts as a contradiction).
/// `?1` to `?9` as in [`APPLY_SESSION`].
pub const FLAG_SESSION_MISMATCH: &str = concat!(
    "UPDATE topup_purchases SET needs_review = 1 WHERE purchase_id = ?1 AND coalesce((",
    session_matches!(),
    "), 0) = 0"
);

/// Session batch, step 3: binds the session and the PaymentIntent and moves
/// the state. A paid purchase never moves back, and a paid fact wins over a
/// failed or expired row (the money was collected). `paid_at` is set once.
/// `?1` purchase id, `?2` target id, `?3` customer id or NULL, `?4` amount,
/// `?5` currency, `?6` livemode, `?7` session id, `?8` payment id or NULL,
/// `?9` fact state (`paid`, `pending`, `failed`, `expired`), `?10` now.
/// Returns the new `state`; no row means the fact did not match.
pub const APPLY_SESSION: &str = concat!(
    "UPDATE topup_purchases SET session_id = ?7, payment_id = coalesce(payment_id, ?8), \
state = CASE WHEN state = 'paid' OR ?9 = 'paid' THEN 'paid' \
WHEN state IN ('failed', 'expired') THEN state ELSE ?9 END, \
paid_at = CASE WHEN paid_at IS NULL AND ?9 = 'paid' THEN ?10 ELSE paid_at END \
WHERE purchase_id = ?1 AND ",
    session_matches!(),
    " RETURNING state"
);

/// Refund batch, step 2: the cumulative refunded amount of a PaymentIntent
/// only grows; a later event with other charge facts marks it unsupported.
/// `?1` payment id, `?2` livemode, `?3` currency, `?4` charged amount,
/// `?5` refunded amount, `?6` now.
pub const UPSERT_REFUND: &str = "INSERT INTO topup_charges \
(payment_id, livemode, currency, charged_minor, refunded_minor, unsupported, updated_at) \
VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6) \
ON CONFLICT(payment_id) DO UPDATE SET \
refunded_minor = CASE WHEN excluded.refunded_minor > topup_charges.refunded_minor \
THEN excluded.refunded_minor ELSE topup_charges.refunded_minor END, \
unsupported = CASE WHEN topup_charges.currency = excluded.currency \
AND topup_charges.charged_minor = excluded.charged_minor \
AND topup_charges.livemode = excluded.livemode \
THEN topup_charges.unsupported ELSE 1 END, \
updated_at = excluded.updated_at";

/// Marks a PaymentIntent whose refund or dispute object this crate cannot
/// read: its purchase holds no credit until an operator looks. `?1` payment
/// id, `?2` livemode, `?3` now.
pub const MARK_UNSUPPORTED: &str = "INSERT INTO topup_charges \
(payment_id, livemode, unsupported, updated_at) VALUES (?1, ?2, 1, ?3) \
ON CONFLICT(payment_id) DO UPDATE SET unsupported = 1, updated_at = excluded.updated_at";

/// Dispute batch, step 2: an open dispute may move to any state; a closed
/// one (`won`, `lost`, `inquiry_closed`) is final, so a late event cannot
/// reopen it. An unreadable dispute is stored as `open` with no currency
/// and amount (P-L3); a later readable event fills them in. A close by an
/// operator ([`super::RESOLVE_DISPUTE`], `operator_closed = 1`) is not
/// final: the next readable event (one with a currency) sets Stripe's
/// status and clears the mark (F5). `?1` dispute id, `?2` payment id, `?3`
/// currency or NULL (unreadable), `?4` amount or NULL, `?5` status, `?6`
/// now.
pub const UPSERT_DISPUTE: &str = "INSERT INTO topup_disputes \
(dispute_id, payment_id, currency, amount_minor, status, updated_at) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
ON CONFLICT(dispute_id) DO UPDATE SET \
currency = coalesce(excluded.currency, topup_disputes.currency), \
amount_minor = coalesce(excluded.amount_minor, topup_disputes.amount_minor), \
status = CASE WHEN topup_disputes.status = 'open' \
OR (topup_disputes.operator_closed = 1 AND excluded.currency IS NOT NULL) \
THEN excluded.status ELSE topup_disputes.status END, \
operator_closed = CASE WHEN excluded.currency IS NOT NULL THEN 0 \
ELSE topup_disputes.operator_closed END, updated_at = excluded.updated_at";

/// Records a failed refund (a notice: credit is not restored by itself).
/// `?1` refund id, `?2` payment id, `?3` currency, `?4` amount, `?5` now.
pub const RECORD_REFUND_FAILURE: &str = "INSERT INTO topup_refund_failures \
(refund_id, payment_id, currency, amount_minor, received_at) \
VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(refund_id) DO NOTHING";

/// Flags the purchase of a PaymentIntent for review. `?1` payment id.
pub const FLAG_PAYMENT: &str = "UPDATE topup_purchases SET needs_review = 1 WHERE payment_id = ?1";

/// Settle, step 1: brings `granted_units` to the entitlement and numbers
/// the change. It changes nothing when the row is already settled, so a
/// repeated batch is harmless. `?1` purchase id or NULL, `?2` payment id
/// or NULL (exactly one is set).
pub const SETTLE: &str = "UPDATE topup_purchases SET settle_seq = settle_seq + 1, \
last_delta = e.entitled - topup_purchases.granted_units, granted_units = e.entitled \
FROM topup_entitlements AS e \
WHERE e.purchase_id = topup_purchases.purchase_id \
AND (topup_purchases.purchase_id = ?1 OR topup_purchases.payment_id = ?2) \
AND topup_purchases.granted_units <> e.entitled";

/// Settle, step 2: writes the ledger entry that step 1 numbered. The key
/// `(purchase_id, seq)` makes it at most once, so `SUM(units)` of a
/// purchase always equals its `granted_units`. `?1` purchase id or NULL,
/// `?2` payment id or NULL, `?3` cause (receipt id), `?4` now. Returns
/// `target_id`, `product_code` and `units` of the new entry: positive for a
/// credit, negative for a reversal, no row when nothing changed.
pub const RECORD_LEDGER: &str = "INSERT INTO topup_ledger \
(purchase_id, seq, target_id, product_code, units, cause_id, created_at) \
SELECT purchase_id, settle_seq, target_id, product_code, last_delta, ?3, ?4 \
FROM topup_purchases WHERE (purchase_id = ?1 OR payment_id = ?2) AND settle_seq > 0 \
ON CONFLICT(purchase_id, seq) DO NOTHING \
RETURNING target_id, product_code, units";

/// The balance of one target in one product. `?1` target id, `?2` product
/// code. Returns `balance` (0 when there is no entry).
pub const SELECT_BALANCE: &str = "SELECT coalesce(sum(units), 0) AS balance \
FROM topup_ledger WHERE target_id = ?1 AND product_code = ?2";

/// Purchases that an operator must look at: flagged rows, unsupported or
/// contradicting charges, open or lost disputes, failed refunds, and a
/// ledger whose sum differs from `granted_units` (a host that split a
/// batch lost a credit). No parameter. Returns `purchase_id`,
/// `payment_id`, `granted_units`.
pub const SELECT_REVIEW: &str = "SELECT p.purchase_id, p.payment_id, p.granted_units \
FROM topup_purchases AS p WHERE p.needs_review = 1 \
OR p.granted_units <> (SELECT coalesce(sum(l.units), 0) FROM topup_ledger AS l \
WHERE l.purchase_id = p.purchase_id) \
OR EXISTS (SELECT 1 FROM topup_refund_failures AS f WHERE f.payment_id = p.payment_id) \
OR EXISTS (SELECT 1 FROM topup_charges AS c WHERE c.payment_id = p.payment_id \
AND (c.unsupported <> 0 OR c.currency <> p.currency OR c.charged_minor <> p.amount_minor)) \
OR EXISTS (SELECT 1 FROM topup_disputes AS d WHERE d.payment_id = p.payment_id \
AND d.status IN ('open', 'lost')) \
ORDER BY p.purchase_id";

/// Receipts that an operator must look at: an owned session event for a
/// purchase id that has no row (money may be collected with no purchase to
/// credit), or an event id seen again with another body. No parameter.
/// Returns `receipt_id`, `purchase_id`, `digest_conflict`.
pub const SELECT_RECEIPT_REVIEW: &str = "SELECT r.receipt_id, r.purchase_id, r.digest_conflict \
FROM topup_receipts AS r WHERE r.digest_conflict = 1 \
OR (r.purchase_id IS NOT NULL AND NOT EXISTS \
(SELECT 1 FROM topup_purchases AS p WHERE p.purchase_id = r.purchase_id)) \
ORDER BY r.receipt_id";
