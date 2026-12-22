//! No `Debug` output and no error holds a typed value, an address, a key
//! or a stamp. (Keys, stamps and statements have no `Debug` at all: the
//! `compile_fail` doc tests of the crate.)

mod support;

use forms::sql::{DailyLimits, SendDecision};
use forms::{Problem, Refusal, StampPolicy};
use support::*;

const SECRETS: [&str; 4] = [
    "Uwase",
    "uwase@example.com",
    "Uwase@Example.com",
    "question",
];

fn assert_clean(text: &str) {
    for secret in SECRETS {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

#[test]
fn debug_of_every_answer_shows_no_value() {
    let accepted = receive(&post(NOW - 10, |_| {}), NOW);
    let Ok(accepted) = accepted else {
        panic!("accepted");
    };
    assert_clean(&format!("{accepted:?} {:?}", accepted.values()));
    assert!(format!("{:?}", accepted.values()).contains("\"email\": <17 chars>"));
    let answers = [
        receive(&post(NOW - 1, |_| {}), NOW),
        receive(&post(NOW - 100_000, |_| {}), NOW),
        receive(&post(NOW - 10, |f| set(f, "name", "U")), NOW),
        receive(
            &post(NOW - 10, |f| f.push((forms::TRAP_FIELD, "Uwase".into()))),
            NOW,
        ),
    ];
    for answer in answers {
        let Err(refusal) = answer else {
            panic!("refused");
        };
        let text = format!("{refusal:?}");
        assert_clean(&text);
        if let Some(entry) = refusal.entry() {
            assert_clean(&format!("{entry:?}"));
        }
    }
    let stamp = stamp(&CONTACT, NOW);
    let posted = post(NOW - 10, |f| {
        set(f, forms::STAMP_FIELD, &format!("{stamp}x"))
    });
    let refusal = receive(&posted, NOW).err().map(|r| format!("{r:?}"));
    let refusal = refusal.unwrap_or_default();
    assert!(refusal.starts_with("BadStamp(Entry"), "{refusal}");
    assert_clean(&refusal);
}

#[test]
fn errors_and_problems_name_no_value() {
    for error in [
        forms::Error::InvalidKey,
        forms::Error::InvalidTime,
        forms::Error::InvalidPolicy,
        forms::Error::Random,
    ] {
        assert_clean(&format!("{error} {error:?}"));
    }
    for problem in [
        Problem::Required,
        Problem::Email,
        Problem::TooLong { max: 3 },
    ] {
        assert_clean(&problem.text());
    }
    assert_clean(&format!(
        "{:?} {:?}",
        StampPolicy::DEFAULT,
        DailyLimits::DEFAULT
    ));
    assert_clean(&format!("{:?}", SendDecision::AlreadySent));
    assert!(Refusal::Malformed.entry().is_none());
}
