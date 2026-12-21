//! The D3 defaults: five attempts, the expiry boundary, unbiased codes.

use super::*;
use crate::random::{code_from_sample, generate_code};

fn issued(key: &ChallengeKeys) -> (ChallengeRecord, DeliverySecrets) {
    issue(
        key,
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap()
}

fn with_attempts(record: &ChallengeRecord, attempts: u32) -> ChallengeRecord {
    ChallengeRecord::restore(
        record.app.clone(),
        record.principal.clone(),
        record.purpose.clone(),
        record.identifier.clone(),
        u64::from(attempts),
        record.code_digest,
        record.link_digest,
        record.expires_at,
        attempts,
        record.attempt_limit,
        None,
    )
    .unwrap()
}

#[test]
fn default_policy_is_ten_minutes_and_five_attempts() {
    let policy = ChallengePolicy::default();
    assert_eq!(policy.lifetime(), Duration::from_secs(600));
    assert_eq!(policy.attempts(), 5);
}

#[test]
fn five_wrong_attempts_then_even_the_right_code_is_refused() {
    let key = keys(20);
    let (record, secrets) = issued(&key);
    let wrong = if secrets.code() == "000000" {
        "000001"
    } else {
        "000000"
    };
    let mut current = with_attempts(&record, 0);
    for expected in 1..=5 {
        match evaluate(
            &key,
            &current,
            "app-a",
            "sign-in",
            record.identifier(),
            Proof::Code(wrong),
            1_001,
        ) {
            Transition::Invalid { next_attempts, .. } => assert_eq!(next_attempts, expected),
            _ => panic!("a wrong code must count one attempt"),
        }
        current = with_attempts(&record, expected);
    }
    for proof in [
        Proof::Code(secrets.code()),
        Proof::Link(secrets.link_token()),
    ] {
        assert!(matches!(
            evaluate(
                &key,
                &current,
                "app-a",
                "sign-in",
                record.identifier(),
                proof,
                1_001
            ),
            Transition::Refused(Refusal::AttemptsExhausted)
        ));
    }
}

#[test]
fn the_last_second_works_and_the_expiry_second_is_refused() {
    let key = keys(21);
    let (record, secrets) = issued(&key);
    assert_eq!(record.expires_at(), 1_600);
    let at = |now| {
        evaluate(
            &key,
            &record,
            "app-a",
            "sign-in",
            record.identifier(),
            Proof::Code(secrets.code()),
            now,
        )
    };
    assert!(matches!(at(1_599), Transition::Proven(_)));
    assert!(matches!(at(1_600), Transition::Refused(Refusal::Expired)));
    assert!(matches!(at(1_601), Transition::Refused(Refusal::Expired)));
}

#[test]
fn code_samples_map_without_bias_and_keep_leading_zeros() {
    let limit = 4_294_000_000_u32;
    assert_eq!(limit, (u32::MAX / 1_000_000) * 1_000_000);
    assert_eq!(code_from_sample(0).as_deref(), Some("000000"));
    assert_eq!(code_from_sample(7).as_deref(), Some("000007"));
    assert_eq!(code_from_sample(999_999).as_deref(), Some("999999"));
    assert_eq!(code_from_sample(1_000_000).as_deref(), Some("000000"));
    assert_eq!(code_from_sample(limit - 1).as_deref(), Some("999999"));
    assert_eq!(code_from_sample(limit), None);
    assert_eq!(code_from_sample(u32::MAX), None);
    // Every accepted residue class has exactly `limit / 10^6` samples.
    assert_eq!(limit % 1_000_000, 0);
}

#[test]
fn generated_codes_are_six_ascii_digits_and_spread_over_the_range() {
    let mut first_digits = [0_u32; 10];
    for _ in 0..2_000 {
        let code = generate_code().unwrap();
        assert_eq!(code.len(), 6);
        assert!(code.bytes().all(|byte| byte.is_ascii_digit()));
        first_digits[usize::from(code.as_bytes()[0] - b'0')] += 1;
    }
    // A loose check that catches a stuck or narrowed generator; the chance
    // that a uniform one fails it is far below one in a billion.
    assert!(first_digits.iter().all(|count| (100..=320).contains(count)));
}

#[test]
fn a_restored_row_cannot_claim_more_attempts_than_its_limit() {
    let key = keys(22);
    let (record, _) = issued(&key);
    assert!(
        ChallengeRecord::restore(
            record.app.clone(),
            record.principal.clone(),
            record.purpose.clone(),
            record.identifier.clone(),
            0,
            record.code_digest,
            record.link_digest,
            record.expires_at,
            6,
            5,
            None,
        )
        .is_err()
    );
}
