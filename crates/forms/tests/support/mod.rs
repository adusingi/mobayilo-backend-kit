//! A contact form, a key and a body builder, shared by the tests.

#![allow(dead_code, reason = "each test file uses a part of the support")]

use forms::{Choice, Field, Form, FormKeys, StampPolicy};

/// A time in Unix seconds (December 2025).
pub const NOW: i64 = 1_766_000_000;

/// The contact form of the tests.
pub const CONTACT: Form = Form::new(
    "contact",
    &[
        Field::line("name", "Your name")
            .required()
            .chars(2, 80)
            .autocomplete("name"),
        Field::email("email", "Your email address").required(),
        Field::choice("topic", "Topic", &TOPICS),
        Field::text("message", "Message")
            .required()
            .chars(10, 3_000)
            .hint("No links, please."),
        Field::hidden("page"),
    ],
);

/// The options of `topic`.
pub const TOPICS: [Choice; 2] = [
    Choice {
        value: "help",
        label: "I need help",
    },
    Choice {
        value: "idea",
        label: "I have an idea",
    },
];

/// Another form, for stamps of another form.
pub const FEEDBACK: Form = Form::new("feedback", &[Field::text("message", "Message").required()]);

/// The keys of the tests.
pub fn keys() -> FormKeys {
    match FormKeys::new(&[7; 32]) {
        Ok(keys) => keys,
        Err(error) => panic!("{error}"),
    }
}

/// A stamp text of `form` made at `at`.
pub fn stamp(form: &Form, at: i64) -> String {
    match keys().stamp(form, at) {
        Ok(stamp) => stamp.as_str().to_owned(),
        Err(error) => panic!("{error}"),
    }
}

/// The valid fields of the contact form.
pub fn valid() -> Vec<(&'static str, String)> {
    vec![
        ("name", "Uwase Mukamana".to_owned()),
        ("email", "Uwase@Example.com".to_owned()),
        ("topic", "idea".to_owned()),
        (
            "message",
            "Hello, I have a question about the kit.".to_owned(),
        ),
        ("page", "/pricing".to_owned()),
    ]
}

/// A urlencoded body of `fields`.
pub fn body(fields: &[(&str, String)]) -> Vec<u8> {
    let mut out = form_urlencoded::Serializer::new(String::new());
    for (name, value) in fields {
        out.append_pair(name, value);
    }
    out.finish().into_bytes()
}

/// The valid fields with a stamp of `at`, and `change` applied.
pub fn post(at: i64, change: impl FnOnce(&mut Vec<(&'static str, String)>)) -> Vec<u8> {
    let mut fields = valid();
    fields.push((forms::STAMP_FIELD, stamp(&CONTACT, at)));
    change(&mut fields);
    body(&fields)
}

/// `CONTACT.receive` with the default policy at `now`.
pub fn receive(body: &[u8], now: i64) -> Result<forms::Accepted, forms::Refusal> {
    match CONTACT.receive(&keys(), body, now, StampPolicy::DEFAULT) {
        Ok(answer) => answer,
        Err(error) => panic!("{error}"),
    }
}

/// Sets field `name` of `fields` to `value`.
pub fn set(fields: &mut [(&'static str, String)], name: &str, value: &str) {
    for field in fields.iter_mut() {
        if field.0 == name {
            field.1 = value.to_owned();
        }
    }
}
