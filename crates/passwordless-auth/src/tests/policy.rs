//! The D3 defaults: five attempts, the expiry boundary, unbiased codes.

use super::*;
use crate::random::{MARKER_LIMIT, code_from_sample, generate_code, generate_marker};

#[test]
fn default_policy_is_ten_minutes_and_five_attempts() {
    let policy = ChallengePolicy::default();
    assert_eq!(policy.lifetime(), Duration::from_secs(600));
    assert_eq!(policy.attempts(), 5);
}

#[test]
fn l2_challenge_and_session_lifetimes_have_hard_maxima() {
    let hour = MAX_CHALLENGE_LIFETIME;
    assert_eq!(hour, Duration::from_secs(3_600));
    assert!(ChallengePolicy::new(hour, 5).is_ok());
    let above = hour + Duration::from_secs(1);
    assert_eq!(ChallengePolicy::new(above, 5), Err(Error::InvalidPolicy));
    let n3 = Duration::from_secs(1_000_000_000_000);
    assert!(ChallengePolicy::new(n3, 5).is_err(), "review 10, N3");
    assert!(ChallengePolicy::new(Duration::from_millis(999), 5).is_err());
    let max = MAX_SESSION_LIFETIME;
    assert_eq!(max, Duration::from_secs(34_560_000));
    assert_eq!(SessionLifetime::new(max).unwrap().seconds(), 34_560_000);
    assert!(SessionLifetime::new(max + Duration::from_secs(1)).is_err());
    assert!(SessionLifetime::new(Duration::from_millis(500)).is_err());
    // 30 days computed in milliseconds and passed as seconds.
    assert!(SessionLifetime::new(Duration::from_secs(2_592_000_000)).is_err());
}

#[test]
fn five_wrong_attempts_then_even_the_right_code_is_refused() {
    let key = keys(20);
    let (record, secrets, _) = issued(&key);
    let wrong = if secrets.code().unwrap() == "000000" {
        "000001"
    } else {
        "000000"
    };
    let reserve = |code| {
        crate::sql::reserve_code("app-a", "sign-in", record.session_digest(), code, 1_001).unwrap()
    };
    for attempts in 1..=5 {
        let slot = reserve(wrong);
        let returned = row(&slot, &record, false, attempts);
        assert!(matches!(
            evaluate(&key, slot.reserved(returned).unwrap(), 1_001),
            Verdict::Refused
        ));
    }
    // The guarded UPDATE returns no sixth row; a forged sixth row is refused
    // before any comparison, even with the right code.
    let slot = reserve(secrets.code().unwrap());
    let returned = row(&slot, &record, false, 6);
    assert_eq!(slot.reserved(returned).err(), Some(Error::InvalidScope));
}

#[test]
fn the_last_second_works_and_the_expiry_second_is_refused() {
    let key = keys(21);
    let (record, secrets, _) = issued(&key);
    assert_eq!(record.expires_at(), 1_600);
    let at = |now| try_code(&key, &record, secrets.code().unwrap(), now);
    assert!(matches!(at(1_599), Verdict::Proven(_)));
    assert!(matches!(at(1_600), Verdict::Refused));
    assert!(matches!(at(1_601), Verdict::Refused));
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
fn a_reserved_row_cannot_claim_more_attempts_than_its_limit() {
    let key = keys(22);
    let (record, secrets, _) = issued(&key);
    let slot = crate::sql::reserve_code(
        "app-a",
        "sign-in",
        record.session_digest(),
        secrets.code().unwrap(),
        1_001,
    )
    .unwrap();
    let mut returned = row(&slot, &record, false, 6);
    returned.attempt_limit = 5;
    assert!(slot.reserved(returned).is_err());
}

#[test]
fn reservation_markers_fit_in_a_javascript_number() {
    // D1 on a Worker binds integers as `f64`; above 2^53 the returned marker
    // would differ from the bound one, and every reservation would fail.
    for _ in 0..1_000 {
        let marker = generate_marker().unwrap();
        assert!((0..MARKER_LIMIT).contains(&marker));
        assert_eq!(marker as f64 as i64, marker);
    }
}
