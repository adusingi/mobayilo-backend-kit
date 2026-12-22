//! The trap field: a value in it refuses the form.

mod support;

use forms::{Refusal, TRAP_FIELD};
use support::*;

#[test]
fn a_filled_trap_refuses_the_form() {
    let posted = post(NOW - 10, |fields| {
        fields.push((TRAP_FIELD, "https://spam.example".into()))
    });
    assert!(matches!(receive(&posted, NOW), Err(Refusal::Trap)));
    assert_eq!(Refusal::Trap.status(), 400);
}

#[test]
fn an_empty_trap_is_what_a_person_sends() {
    let posted = post(NOW - 10, |fields| fields.push((TRAP_FIELD, String::new())));
    assert!(receive(&posted, NOW).is_ok());
}

#[test]
fn the_trap_name_has_no_autofill_meaning() {
    // The tokens of the HTML autofill list that a browser or a password
    // manager reads in a name; the trap name contains none of them.
    for token in [
        "name",
        "email",
        "mail",
        "tel",
        "phone",
        "address",
        "street",
        "city",
        "zip",
        "postal",
        "country",
        "url",
        "website",
        "company",
        "organization",
        "user",
        "login",
        "pass",
        "card",
        "cc-",
        "birth",
        "bday",
        "sex",
        "title",
        "nick",
        "code",
        "otp",
    ] {
        assert!(!TRAP_FIELD.contains(token), "{token}");
    }
}
