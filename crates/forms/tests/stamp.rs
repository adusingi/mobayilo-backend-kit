//! The signed stamp: what it refuses, and what it lets the page show again.

mod support;

use forms::{FormKeys, Refusal, STAMP_FIELD, StampPolicy};
use support::*;

#[test]
fn a_stamp_of_the_right_age_is_accepted() {
    assert!(
        receive(&post(NOW - 3, |_| {}), NOW).is_ok(),
        "3 s is enough"
    );
    assert!(
        receive(&post(NOW - 86_400, |_| {}), NOW).is_ok(),
        "24 h still"
    );
}

#[test]
fn a_missing_or_changed_stamp_is_refused() {
    let missing = body(&valid());
    assert!(matches!(receive(&missing, NOW), Err(Refusal::BadStamp(_))));
    let good = stamp(&CONTACT, NOW - 60);
    let mut changed = Vec::new();
    // Each part of the stamp: the version, the time, the nonce and the MAC.
    for at in [0, 2, 13, good.len() - 1] {
        let mut text = good.clone().into_bytes();
        text[at] = if text[at] == b'1' { b'2' } else { b'1' };
        changed.push(String::from_utf8(text).unwrap_or_default());
    }
    changed.push(format!("{good}0"));
    changed.push(good.to_uppercase());
    changed.push(good.replacen('.', ".0", 1));
    for text in changed {
        let posted = post(NOW, |fields| set(fields, STAMP_FIELD, &text));
        assert!(
            matches!(receive(&posted, NOW), Err(Refusal::BadStamp(_))),
            "a changed stamp is refused"
        );
    }
}

#[test]
fn the_stamp_of_another_form_or_key_is_refused() {
    let other_form = stamp(&FEEDBACK, NOW - 60);
    let posted = post(NOW, |fields| set(fields, STAMP_FIELD, &other_form));
    assert!(matches!(receive(&posted, NOW), Err(Refusal::BadStamp(_))));
    let other_keys = FormKeys::new(&[8; 32]).unwrap_or_else(|e| panic!("{e}"));
    let other_key = other_keys
        .stamp(&CONTACT, NOW - 60)
        .map(|s| s.as_str().to_owned());
    let other_key = other_key.unwrap_or_else(|e| panic!("{e}"));
    let posted = post(NOW, |fields| set(fields, STAMP_FIELD, &other_key));
    assert!(matches!(receive(&posted, NOW), Err(Refusal::BadStamp(_))));
}

#[test]
fn a_send_faster_than_three_seconds_shows_the_values_again() {
    for age in [0, 2, -5] {
        let answer = receive(&post(NOW - age, |_| {}), NOW);
        let Err(Refusal::TooFast(entry)) = answer else {
            panic!("age {age}: too fast");
        };
        assert_eq!(entry.value("name"), Some("Uwase Mukamana"));
        assert!(!entry.has_problems());
    }
}

#[test]
fn a_stamp_older_than_a_day_shows_the_values_again() {
    let answer = receive(&post(NOW - 86_401, |_| {}), NOW);
    let Err(Refusal::TooOld(entry)) = answer else {
        panic!("too old");
    };
    assert_eq!(
        entry.value("message"),
        Some("Hello, I have a question about the kit.")
    );
    // The problems of the fields come with it.
    let answer = receive(&post(NOW - 1, |f| set(f, "email", "nope")), NOW);
    let Err(Refusal::TooFast(entry)) = answer else {
        panic!("too fast");
    };
    assert_eq!(entry.problem("email"), Some(forms::Problem::Email));
}

#[test]
fn the_app_sets_both_times() {
    let policy = StampPolicy::new(10, 60).unwrap_or_else(|e| panic!("{e}"));
    let keys = keys();
    let at = |age: i64| CONTACT.receive(&keys, &post(NOW - age, |_| {}), NOW, policy);
    assert!(matches!(at(9), Ok(Err(Refusal::TooFast(_)))));
    assert!(matches!(at(10), Ok(Ok(_))));
    assert!(matches!(at(60), Ok(Ok(_))));
    assert!(matches!(at(61), Ok(Err(Refusal::TooOld(_)))));
    assert!(StampPolicy::new(60, 60).is_err());
    assert!(StampPolicy::new(0, 7 * 86_400 + 1).is_err());
    assert!(StampPolicy::new(0, 7 * 86_400).is_ok());
}

#[test]
fn stamps_are_new_each_time_and_short() {
    let (a, b) = (stamp(&CONTACT, NOW), stamp(&CONTACT, NOW));
    assert_ne!(a, b, "a random nonce in each stamp");
    assert!(a.len() <= forms::MAX_STAMP_BYTES);
    assert!(a.starts_with(&format!("1.{NOW}.")));
}

#[test]
fn milliseconds_and_short_keys_are_refused() {
    let keys = keys();
    assert_eq!(
        keys.stamp(&CONTACT, NOW * 1000).err(),
        Some(forms::Error::InvalidTime)
    );
    let answer = CONTACT.receive(&keys, b"", NOW * 1000, StampPolicy::DEFAULT);
    assert_eq!(answer.err(), Some(forms::Error::InvalidTime));
    assert!(FormKeys::new(&[7; 31]).is_err());
}

#[test]
fn a_bad_stamp_keeps_the_typed_values_and_their_problems() {
    // A page that was open during a change of the master key.
    let posted = post(NOW - 60, |fields| {
        set(fields, STAMP_FIELD, "1.0.0.0");
        set(fields, "email", "not an address");
    });
    let Err(Refusal::BadStamp(entry)) = receive(&posted, NOW) else {
        panic!("a bad stamp is refused with the entry");
    };
    assert_eq!(entry.value("name"), Some("Uwase Mukamana"));
    assert_eq!(entry.value("email"), Some("not an address"));
    assert!(entry.problem("email").is_some(), "the problem stays");
    assert!(entry.problem("name").is_none());
}
