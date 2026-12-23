//! The checks of a subscribe request.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use newsletter::{Consent, Error, MAX_NAME_CHARS, Subscription};

fn new(address: &str, name: Option<&str>) -> Result<Subscription, Error> {
    Subscription::new("news", address, name, "footer")
}

#[test]
fn the_address_is_stored_in_lowercase_without_spaces() {
    let s = new("  Ana.Uwase@Example.COM ", None).unwrap();
    assert_eq!(s.address(), "ana.uwase@example.com");
    assert_eq!(s.list(), "news");
}

#[test]
fn every_alias_of_one_inbox_has_one_mailbox() {
    for (typed, mailbox) in [
        ("Ana@Example.com", "ana@example.com"),
        ("ana+news@example.com", "ana@example.com"),
        ("ana+a+b@example.com", "ana@example.com"),
        ("a.na@example.com", "a.na@example.com"),
        ("a.na+x@example.com", "a.na@example.com"),
        ("ana@gmail.com", "ana@gmail.com"),
        ("A.N.A+x@GMAIL.com", "ana@gmail.com"),
        ("ana@googlemail.com", "ana@gmail.com"),
        ("an.a+1@googlemail.com", "ana@gmail.com"),
        ("a.na@mail.gmail.com", "a.na@mail.gmail.com"),
    ] {
        let s = new(typed, None).unwrap();
        assert_eq!(s.mailbox(), mailbox, "{typed}");
        assert_eq!(s.address(), typed.to_ascii_lowercase(), "{typed}");
    }
}

#[test]
fn an_address_without_a_local_part_before_the_tag_is_refused() {
    for bad in ["+news@example.com", "+@example.com", "+a.b@gmail.com"] {
        assert!(
            matches!(new(bad, None), Err(Error::InvalidAddress)),
            "{bad}"
        );
    }
}

#[test]
fn an_address_that_mail_delivery_refuses_is_refused() {
    for bad in [
        "",
        "ana",
        "ana@localhost",
        "ana@example.test",
        "ana@@example.com",
        "ana uwase@example.com",
        "anaé@example.com",
        "ana@example.com\r\nBcc: x@example.com",
    ] {
        assert!(
            matches!(new(bad, None), Err(Error::InvalidAddress)),
            "{bad:?}"
        );
    }
    let long = format!("{}@example.com", "a".repeat(250));
    assert!(matches!(new(&long, None), Err(Error::InvalidAddress)));
}

#[test]
fn a_name_is_optional_trimmed_and_follows_the_display_rule() {
    assert!(new("a@example.com", None).is_ok());
    assert!(new("a@example.com", Some("   ")).is_ok());
    assert!(new("a@example.com", Some(" Ana ")).is_ok());
    assert!(new("a@example.com", Some(&"é".repeat(MAX_NAME_CHARS))).is_ok());
    for bad in [
        "é".repeat(MAX_NAME_CHARS + 1),
        "Ana\nBob".to_owned(),
        "Ana\u{202E}".to_owned(),
        "Ana\u{2028}Bob".to_owned(),
        "\u{200B}".to_owned(),
    ] {
        assert!(
            matches!(new("a@example.com", Some(&bad)), Err(Error::InvalidName)),
            "{bad:?}"
        );
    }
}

#[test]
fn the_list_and_the_labels_have_a_small_alphabet() {
    let ok = |list, source| Subscription::new(list, "a@example.com", None, source);
    assert!(ok("news.weekly-2", "Footer_Form").is_ok());
    assert!(Consent::new(None, "2026-12:v1").is_ok());
    let long = "a".repeat(65);
    for list in ["", "News", "news letter", long.as_str(), "news/1"] {
        assert!(
            matches!(ok(list, "footer"), Err(Error::InvalidList)),
            "{list:?}"
        );
    }
    for label in ["", "v 1", "v1\n", long.as_str(), "é"] {
        assert!(matches!(ok("news", label), Err(Error::InvalidLabel)));
        assert!(matches!(
            Consent::new(None, label),
            Err(Error::InvalidLabel)
        ));
    }
}

#[test]
fn the_name_of_the_confirm_has_the_rules_of_the_subscribe() {
    assert!(Consent::new(Some(" Ana "), "v1").is_ok());
    assert!(Consent::new(Some("  "), "v1").is_ok());
    for bad in ["Ana\nBob", "Ana\u{202E}", &"é".repeat(MAX_NAME_CHARS + 1)] {
        assert!(
            matches!(Consent::new(Some(bad), "v1"), Err(Error::InvalidName)),
            "{bad:?}"
        );
    }
}

#[test]
fn errors_show_no_value() {
    let Err(error) = new("Secret.Person@example.test", Some("Secret Name")) else {
        panic!("refused");
    };
    for text in [format!("{error:?}"), error.to_string()] {
        assert!(!text.to_lowercase().contains("secret"), "{text}");
    }
}
