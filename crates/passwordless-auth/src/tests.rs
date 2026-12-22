//! Unit tests for issuance, reservation, comparison and isolation.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod confirm;
mod known_answers;
mod limits;
mod network;
mod policy;
mod request;
mod request_limits;
mod sql;

use super::*;
use crate::keys::proof_digest;

fn keys(byte: u8) -> ChallengeKeys {
    ChallengeKeys::new(&[byte; 32]).unwrap()
}

/// A challenge whose email carries the code and the link.
fn issued(key: &ChallengeKeys) -> (ChallengeRecord, DeliverySecrets, PendingSession) {
    let policy = ChallengePolicy::default();
    let new = issue(key, policy, "app-a", "user-1", "sign-in", 1_000).unwrap();
    match new.decide::<()>(Ok(&[1])) {
        SendDecision::Send(delivery) => delivery.into_parts(),
        SendDecision::Refuse(_) => panic!("one row with a code is a send"),
    }
}

/// The row that the database returns for `reserve` on `record` after
/// `attempts` reservations, with the code or the link digest.
fn row(
    reserve: &crate::sql::Reserve<'_>,
    record: &ChallengeRecord,
    link: bool,
    attempts: i64,
) -> ReservedRow {
    ReservedRow {
        identifier: record.identifier().to_owned(),
        principal: record.principal().to_owned(),
        digest: if link {
            record.link_digest().to_vec()
        } else {
            record.code_digest().to_vec()
        },
        expires_at: record.expires_at(),
        attempts,
        attempt_limit: i64::from(record.attempt_limit()),
        reservation: reserve.marker(),
    }
}

/// The confirm `POST` of a link, with the same nonce in cookie and form.
fn confirmed(identifier: &str, token: &str, shown: &str) -> crate::sql::LinkConfirmation {
    let nonce = "c".repeat(64);
    let cookie = format!("{CONFIRM_COOKIE_PREFIX}{identifier}={nonce}");
    let body = format!("id={identifier}&token={token}&principal={shown}&nonce={nonce}");
    crate::sql::LinkConfirmation::from_post("POST", Some(&cookie), &body).unwrap()
}

/// Reserves one attempt for `code` on `record` and compares it at `now`.
fn try_code(key: &ChallengeKeys, record: &ChallengeRecord, code: &str, now: i64) -> Verdict {
    let reserve =
        crate::sql::reserve_code("app-a", "sign-in", record.session_digest(), code, now).unwrap();
    let row = row(&reserve, record, false, 1);
    evaluate(key, reserve.reserved(row).unwrap(), now)
}

#[test]
fn defaults_issue_six_digits_a_256_bit_link_and_a_pending_session() {
    let (record, secrets, pending) = issued(&keys(7));
    assert_eq!(secrets.code().unwrap().len(), 6);
    assert!(
        secrets
            .code()
            .unwrap()
            .bytes()
            .all(|byte| byte.is_ascii_digit())
    );
    assert_eq!(secrets.link_token().len(), 64);
    assert_eq!(pending.token().len(), 64);
    assert_ne!(pending.token(), secrets.link_token());
    assert_eq!(record.session_digest(), &session_digest(pending.token()));
    assert_eq!(record.expires_at(), 1_600);
    assert_eq!(record.attempt_limit(), 5);
}

#[test]
fn code_and_link_are_alternative_proofs_of_one_row() {
    let key = keys(8);
    let (record, secrets, _) = issued(&key);
    assert!(matches!(
        try_code(&key, &record, secrets.code().unwrap(), 1_001),
        Verdict::Proven(_)
    ));
    let confirmation = confirmed(record.identifier(), secrets.link_token(), "user-1");
    let reserve = crate::sql::reserve_link("app-a", "sign-in", &confirmation, 1_001).unwrap();
    let row = row(&reserve, &record, true, 1);
    let Verdict::Proven(proposal) = evaluate(&key, reserve.reserved(row).unwrap(), 1_001) else {
        panic!("the link is proven");
    };
    assert_eq!(proposal.identifier(), record.identifier());
    assert_eq!(proposal.principal(), "user-1");
}

#[test]
fn malformed_wrong_and_expired_proofs_give_the_same_refusal() {
    let key = keys(9);
    let (record, secrets, _) = issued(&key);
    let wrong = if secrets.code().unwrap() == "000000" {
        "000001"
    } else {
        "000000"
    };
    for (code, now) in [
        ("123", 1_001),
        (wrong, 1_001),
        (secrets.code().unwrap(), 1_600),
    ] {
        assert!(matches!(
            try_code(&key, &record, code, now),
            Verdict::Refused
        ));
    }
    // A code presented as a link is compared with the link key: refused.
    let confirmation = confirmed(record.identifier(), secrets.code().unwrap(), "user-1");
    let reserve = crate::sql::reserve_link("app-a", "sign-in", &confirmation, 1_001).unwrap();
    let row = row(&reserve, &record, true, 1);
    assert!(matches!(
        evaluate(&key, reserve.reserved(row).unwrap(), 1_001),
        Verdict::Refused
    ));
}

#[test]
fn only_the_row_that_the_reservation_wrote_can_be_compared() {
    let key = keys(12);
    let (record, secrets, _) = issued(&key);
    let reserve = |now| {
        crate::sql::reserve_code(
            "app-a",
            "sign-in",
            record.session_digest(),
            secrets.code().unwrap(),
            now,
        )
        .unwrap()
    };
    // A row read without reserving carries another (or no) marker.
    let first = reserve(1_001);
    let mut stale = row(&first, &record, false, 1);
    stale.reservation = reserve(1_001).marker();
    assert_eq!(first.reserved(stale).err(), Some(Error::InvalidScope));
    // Zero attempts means that no slot was counted.
    let second = reserve(1_001);
    let unreserved = row(&second, &record, false, 0);
    assert!(second.reserved(unreserved).is_err());
    // A digest of the wrong length is refused.
    let third = reserve(1_001);
    let mut short = row(&third, &record, false, 1);
    short.digest.pop();
    assert!(third.reserved(short).is_err());
}

#[test]
fn a_link_reservation_accepts_only_the_shown_principal_and_identifier() {
    let key = keys(13);
    let (record, secrets, _) = issued(&key);
    for (identifier, shown) in [
        (record.identifier(), "user-2"),
        ("12345678-1234-4234-8234-123456789abc", "user-1"),
    ] {
        let confirmation = confirmed(identifier, secrets.link_token(), shown);
        let reserve = crate::sql::reserve_link("app-a", "sign-in", &confirmation, 1_001).unwrap();
        let row = row(&reserve, &record, true, 1);
        assert!(reserve.reserved(row).is_err());
    }
}

#[test]
fn app_purpose_and_key_are_isolated_and_leading_zero_is_preserved() {
    let key = keys(10);
    let other_key = keys(11);
    let id = "12345678-1234-4234-8234-123456789abc";
    let digest = proof_digest(&key.code, "app-a", "sign-in", "user-1", id, b"012345");
    let pending = [5_u8; 32];
    let attempt = |keys: &ChallengeKeys, app: &str, purpose: &str, code: &str| {
        let reserve = crate::sql::reserve_code(app, purpose, &pending, code, 1_000).unwrap();
        let row = ReservedRow {
            identifier: id.to_owned(),
            principal: "user-1".to_owned(),
            digest: digest.to_vec(),
            expires_at: 2_000,
            attempts: 1,
            attempt_limit: 12,
            reservation: reserve.marker(),
        };
        matches!(
            evaluate(keys, reserve.reserved(row).unwrap(), 1_000),
            Verdict::Proven(_)
        )
    };
    assert!(attempt(&key, "app-a", "sign-in", " 012345\n"));
    assert!(!attempt(&key, "app-b", "sign-in", "012345"));
    assert!(!attempt(&key, "app-a", "reset", "012345"));
    assert!(!attempt(&other_key, "app-a", "sign-in", "012345"));
}

#[test]
fn csrf_state_is_compared_in_constant_time_and_by_length() {
    let state = [9_u8; 32];
    assert!(csrf_matches(&state, &[9_u8; 32]));
    assert!(!csrf_matches(&state, &[8_u8; 32]));
    assert!(!csrf_matches(&state, &[9_u8; 31]));
    assert!(!csrf_matches(&state, &[]));
}
