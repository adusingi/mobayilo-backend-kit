//! The trap field: a value in it refuses the form.

mod support;

use forms::{Refusal, TRAP_FIELD};
use support::*;

#[test]
fn a_filled_trap_refuses_the_form() {
    let posted = post(NOW - 10, |fields| {
        fields.push((TRAP_FIELD, "https://spam.example".into()))
    });
    let refusal = receive(&posted, NOW).err();
    assert!(matches!(refusal, Some(Refusal::Trap(_))));
    assert_eq!(refusal.map(|r| r.status()), Some(400));
}

#[test]
fn a_filled_trap_keeps_the_typed_values_and_their_problems() {
    // A password manager filled the trap of a person: the page shows the
    // values again, so the person loses nothing.
    let posted = post(NOW - 10, |fields| {
        fields.push((TRAP_FIELD, "Uwase".into()));
        set(fields, "message", "Short");
    });
    let Err(Refusal::Trap(entry)) = receive(&posted, NOW) else {
        panic!("a filled trap is refused with the entry");
    };
    assert_eq!(entry.value("name"), Some("Uwase Mukamana"));
    assert_eq!(entry.value("message"), Some("Short"));
    assert!(entry.problem("message").is_some(), "the problem stays");
    // The trap is not a field of the form: it never comes back filled.
    assert_eq!(entry.value(TRAP_FIELD), None);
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
