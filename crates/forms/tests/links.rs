//! The link limit: what it stops, and that the error says so.

mod support;

use forms::{Field, Form, FormKeys, Problem, Refusal, STAMP_FIELD, StampPolicy};
use support::*;

const OPEN: Form = Form::new(
    "open",
    &[
        Field::text("message", "Message").links(None),
        Field::text("strict", "Strict").links(Some(0)),
        Field::line("name", "Name"),
    ],
);

fn message_problem(text: &str) -> Option<Problem> {
    match receive(&post(NOW - 10, |f| set(f, "message", text)), NOW) {
        Err(Refusal::Invalid(entry)) => entry.problem("message"),
        Ok(_) => None,
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn two_links_pass_and_a_third_is_refused() {
    assert_eq!(
        message_problem("See https://a.example and www.b.example please"),
        None
    );
    let three = "Buy http://a.example HTTPS://b.example and WWW.c.example now";
    assert_eq!(
        message_problem(three),
        Some(Problem::TooManyLinks { max: 2 })
    );
}

#[test]
fn a_link_with_www_counts_once() {
    let two = "Visit https://www.a.example and http://www.b.example today";
    assert_eq!(message_problem(two), None);
}

#[test]
fn the_error_says_what_to_change() {
    let text = Problem::TooManyLinks { max: 2 }.text();
    assert!(text.contains("at most 2 links"), "{text}");
    assert!(
        Problem::TooManyLinks { max: 0 }
            .text()
            .contains("Remove the links")
    );
}

#[test]
fn the_app_can_change_the_limit_or_turn_it_off() {
    let keys = FormKeys::new(&[7; 32]).unwrap_or_else(|e| panic!("{e}"));
    let stamp = keys.stamp(&OPEN, NOW - 10).map(|s| s.as_str().to_owned());
    let links = "https://a.example ".repeat(5);
    let fields = [
        ("message", links.clone()),
        ("strict", "one www.a.example".to_owned()),
        ("name", links),
        (STAMP_FIELD, stamp.unwrap_or_else(|e| panic!("{e}"))),
    ];
    let answer = OPEN.receive(&keys, &body(&fields), NOW, StampPolicy::DEFAULT);
    let Ok(Err(Refusal::Invalid(entry))) = answer else {
        panic!("invalid");
    };
    assert_eq!(entry.problem("message"), None, "turned off");
    assert_eq!(
        entry.problem("strict"),
        Some(Problem::TooManyLinks { max: 0 })
    );
    assert_eq!(
        entry.problem("name"),
        Some(Problem::TooManyLinks { max: 2 }),
        "a line too"
    );
}
