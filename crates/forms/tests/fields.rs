//! Reading a `POST` and the checks of each field.

mod support;

use forms::{Field, Form, Problem, Refusal, STAMP_FIELD};
use support::*;

fn problems(change: impl FnOnce(&mut Vec<(&'static str, String)>)) -> Vec<(&'static str, Problem)> {
    match receive(&post(NOW - 10, change), NOW) {
        Err(Refusal::Invalid(entry)) => entry.problems().map(|(f, p)| (f.name, p)).collect(),
        Ok(_) => Vec::new(),
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn valid_values_are_checked_and_normalized() {
    let accepted = receive(
        &post(NOW - 10, |f| {
            set(f, "name", "  Uwase Mukamana \n");
            set(f, "message", "Line one\r\nLine two\rthree  ");
        }),
        NOW,
    );
    let Ok(accepted) = accepted else {
        panic!("valid");
    };
    let values = accepted.values();
    assert_eq!(values.get("name"), Some("Uwase Mukamana"));
    assert_eq!(values.get("email"), Some("uwase@example.com"), "lowercase");
    assert_eq!(values.get("message"), Some("Line one\nLine two\nthree"));
    assert_eq!(values.get("page"), Some("/pricing"));
    assert_eq!(values.get("unknown"), None);
}

#[test]
fn a_field_that_comes_twice_refuses_the_form() {
    let posted = post(NOW - 10, |f| f.push(("email", "other@example.com".into())));
    assert!(matches!(receive(&posted, NOW), Err(Refusal::Malformed)));
    let posted = post(NOW - 10, |f| {
        f.push((STAMP_FIELD, stamp(&CONTACT, NOW - 10)))
    });
    assert!(matches!(receive(&posted, NOW), Err(Refusal::Malformed)));
}

#[test]
fn unknown_fields_are_ignored_and_missing_ones_are_empty() {
    assert!(problems(|f| f.push(("utm_source", "x".into()))).is_empty());
    assert_eq!(
        problems(|f| f.retain(|(name, _)| *name != "name")),
        vec![("name", Problem::Required)]
    );
    assert!(
        problems(|f| f.retain(|(name, _)| *name != "topic")).is_empty(),
        "optional"
    );
}

#[test]
fn each_field_has_its_problem_and_the_values_stay() {
    let answer = receive(
        &post(NOW - 10, |f| {
            set(f, "name", "A");
            set(f, "email", "not an address");
            set(f, "topic", "other");
            set(f, "message", &"x".repeat(3_001));
        }),
        NOW,
    );
    let Err(Refusal::Invalid(entry)) = answer else {
        panic!("invalid");
    };
    let found: Vec<_> = entry.problems().map(|(f, p)| (f.name, p)).collect();
    assert_eq!(
        found,
        vec![
            ("name", Problem::TooShort { min: 2 }),
            ("email", Problem::Email),
            ("topic", Problem::Choice),
            ("message", Problem::TooLong { max: 3_000 }),
        ]
    );
    assert_eq!(
        entry.value("email"),
        Some("not an address"),
        "kept as typed"
    );
    assert_eq!(entry.value("name"), Some("A"));
}

#[test]
fn lengths_count_characters_not_bytes() {
    assert!(problems(|f| set(f, "name", "Ngăn")).is_empty());
    assert!(problems(|f| set(f, "message", &"ü".repeat(3_000))).is_empty());
    assert_eq!(
        problems(|f| set(f, "message", "short    ")),
        vec![("message", Problem::TooShort { min: 10 })]
    );
}

#[test]
fn an_address_is_accepted_only_as_mail_delivery_accepts_a_reply_to() {
    for bad in [
        "a@b",
        "a@localhost",
        "a@example.test",
        "a b@example.com",
        "ü@example.com",
    ] {
        assert_eq!(
            problems(|f| set(f, "email", bad)),
            vec![("email", Problem::Email)],
            "{bad}"
        );
    }
    for good in ["A.B+c@Example.COM", "x@sub.example.org"] {
        assert!(problems(|f| set(f, "email", good)).is_empty(), "{good}");
        let lower = good.to_ascii_lowercase();
        let message = mail_delivery::Message::new("t", "t@example.com", "t", "t", None);
        assert!(message.and_then(|m| m.with_reply_to(lower)).is_ok());
    }
}

#[test]
fn a_body_larger_than_the_form_allows_is_refused() {
    let limit = CONTACT.max_body_bytes();
    let posted = post(NOW - 10, |f| f.push(("padding", "x".repeat(limit))));
    assert!(matches!(receive(&posted, NOW), Err(Refusal::TooLarge)));
    // Every field at its longest in the longest encoding still fits.
    let posted = post(NOW - 10, |f| set(f, "message", &"\u{10FFFF}".repeat(3_000)));
    assert!(posted.len() <= limit);
}

#[test]
fn an_entry_can_be_filled_by_the_app() {
    let mut entry = forms::Entry::new(&CONTACT);
    assert!(entry.set("page", "/about"));
    assert!(!entry.set("missing", "x"));
    assert_eq!(entry.value("page"), Some("/about"));
    const SMALL: Form = Form::new("small", &[Field::line("a", "A")]);
    let small = SMALL;
    assert_eq!(forms::Entry::new(&small).value("a"), Some(""));
}

#[test]
fn one_line_fields_lose_every_control_and_line_separator() {
    // A name that imitates a header line of the email.
    let posted = post(NOW - 10, |f| {
        set(
            f,
            "name",
            "Uwase\u{2028}Subject: x\u{2029}\u{85}\u{1b}[2J\u{7f}\t\r\nBcc: y\u{0}",
        );
    });
    let accepted = receive(&posted, NOW).unwrap_or_else(|r| panic!("{r:?}"));
    assert_eq!(
        accepted.values().get("name"),
        Some("UwaseSubject: x[2JBcc: y")
    );
}

#[test]
fn a_text_keeps_its_line_breaks_and_loses_nul() {
    let posted = body(&{
        let mut fields = valid();
        fields.push((STAMP_FIELD, stamp(&CONTACT, NOW - 10)));
        fields
    });
    // A raw %00 in the urlencoded body, as a script sends it.
    let mut text = String::from_utf8(posted).unwrap_or_default();
    text = text.replace("Hello%2C", "Hel%00lo%2C%0D%0Atwo%0Dthree");
    let accepted = receive(text.as_bytes(), NOW).unwrap_or_else(|r| panic!("{r:?}"));
    assert_eq!(
        accepted.values().get("message"),
        Some("Hello,\ntwo\nthree I have a question about the kit.")
    );
}
