//! Unit tests for issuance, evaluation and isolation of keys and scopes.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod known_answers;
mod limits;
mod policy;
mod sql;

use super::*;
use crate::keys::proof_digest;

fn keys(byte: u8) -> ChallengeKeys {
    ChallengeKeys::new(&[byte; 32]).unwrap()
}

#[test]
fn defaults_issue_six_digits_and_a_256_bit_link() {
    let (record, secrets) = issue(
        &keys(7),
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap();
    assert_eq!(secrets.code().len(), 6);
    assert!(secrets.code().bytes().all(|byte| byte.is_ascii_digit()));
    assert_eq!(secrets.link_token().len(), 64);
    assert_eq!(record.expires_at(), 1_600);
    assert_eq!(record.attempt_limit(), 5);
}

#[test]
fn code_and_link_are_alternative_proofs_of_one_row() {
    let key = keys(8);
    let (record, secrets) = issue(
        &key,
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap();
    for proof in [
        Proof::Code(secrets.code()),
        Proof::Link(secrets.link_token()),
    ] {
        assert!(matches!(
            evaluate(
                &key,
                &record,
                "app-a",
                "sign-in",
                record.identifier(),
                proof,
                1_001
            ),
            Transition::Proven(_)
        ));
    }
}

#[test]
fn malformed_expired_exhausted_and_consumed_records_refuse() {
    let key = keys(9);
    let (record, secrets) = issue(
        &key,
        ChallengePolicy::new(Duration::from_secs(1), 1).unwrap(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap();
    assert!(matches!(
        evaluate(
            &key,
            &record,
            "app-a",
            "sign-in",
            record.identifier(),
            Proof::Code("123"),
            1_000
        ),
        Transition::Invalid {
            next_attempts: 1,
            ..
        }
    ));
    assert!(matches!(
        evaluate(
            &key,
            &record,
            "app-a",
            "sign-in",
            record.identifier(),
            Proof::Code(secrets.code()),
            1_001
        ),
        Transition::Refused(Refusal::Expired)
    ));
    let exhausted = ChallengeRecord::restore(
        record.app.clone(),
        record.principal.clone(),
        record.purpose.clone(),
        record.identifier.clone(),
        1,
        record.code_digest,
        record.link_digest,
        record.expires_at,
        1,
        1,
        None,
    )
    .unwrap();
    assert!(matches!(
        evaluate(
            &key,
            &exhausted,
            "app-a",
            "sign-in",
            exhausted.identifier(),
            Proof::Code(secrets.code()),
            1_000
        ),
        Transition::Refused(Refusal::AttemptsExhausted)
    ));
    let consumed = ChallengeRecord::restore(
        record.app.clone(),
        record.principal.clone(),
        record.purpose.clone(),
        record.identifier.clone(),
        1,
        record.code_digest,
        record.link_digest,
        record.expires_at,
        0,
        1,
        Some(1_000),
    )
    .unwrap();
    assert!(matches!(
        evaluate(
            &key,
            &consumed,
            "app-a",
            "sign-in",
            consumed.identifier(),
            Proof::Link(secrets.link_token()),
            1_000
        ),
        Transition::Refused(Refusal::Consumed)
    ));
}

#[test]
fn app_purpose_and_key_are_isolated_and_leading_zero_is_preserved() {
    let key = keys(10);
    let other_key = keys(11);
    let id = "12345678-1234-4234-8234-123456789abc".to_owned();
    let code = "012345";
    let record = ChallengeRecord::restore(
        "app-a".into(),
        "user-1".into(),
        "sign-in".into(),
        id.clone(),
        0,
        proof_digest(
            &key.code,
            "app-a",
            "sign-in",
            "user-1",
            &id,
            code.as_bytes(),
        ),
        [0; 32],
        2_000,
        0,
        12,
        None,
    )
    .unwrap();
    assert!(matches!(
        evaluate(
            &key,
            &record,
            "app-a",
            "sign-in",
            &id,
            Proof::Code(" 012345\n"),
            1_000
        ),
        Transition::Proven(_)
    ));
    assert!(matches!(
        evaluate(
            &key,
            &record,
            "app-b",
            "sign-in",
            &id,
            Proof::Code(code),
            1_000
        ),
        Transition::Refused(Refusal::ScopeMismatch)
    ));
    assert!(matches!(
        evaluate(
            &key,
            &record,
            "app-a",
            "reset",
            &id,
            Proof::Code(code),
            1_000
        ),
        Transition::Refused(Refusal::ScopeMismatch)
    ));
    assert!(matches!(
        evaluate(
            &other_key,
            &record,
            "app-a",
            "sign-in",
            &id,
            Proof::Code(code),
            1_000
        ),
        Transition::Invalid { .. }
    ));
}
