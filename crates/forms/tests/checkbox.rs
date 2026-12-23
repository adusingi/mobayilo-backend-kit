//! The checkbox field: its definition, its reading, its checked value and
//! its HTML.

mod support;

use forms::{
    DefinitionError, Entry, Field, Form, Kind, Page, Problem, Refusal, STAMP_FIELD, StampPolicy,
};
use support::{NOW, body, keys};

/// A newsletter form with an optional box.
const NEWS: Form = Form::new(
    "news",
    &[
        Field::email("email", "Your email address").required(),
        Field::checkbox("updates", "Send me the news").hint("About once a month."),
    ],
);

/// A form whose box must be checked.
const AGREE: Form = Form::new(
    "agree",
    &[
        Field::line("name", "Name").required(),
        Field::checkbox("terms", "I accept the terms").required(),
    ],
);

fn leak(fields: Vec<Field>) -> &'static [Field] {
    Box::leak(fields.into_boxed_slice())
}

/// `form.receive` of `fields` with a valid stamp.
fn send(form: &Form, fields: &[(&str, &str)]) -> Result<forms::Accepted, Refusal> {
    let mut all: Vec<(&str, String)> = fields.iter().map(|(n, v)| (*n, (*v).to_owned())).collect();
    let stamp = keys()
        .stamp(form, NOW - 10)
        .unwrap_or_else(|e| panic!("{e}"));
    all.push((STAMP_FIELD, stamp.as_str().to_owned()));
    match form.receive(&keys(), &body(&all), NOW, StampPolicy::DEFAULT) {
        Ok(answer) => answer,
        Err(error) => panic!("{error}"),
    }
}

fn problems(answer: Result<forms::Accepted, Refusal>) -> Vec<(&'static str, Problem)> {
    match answer {
        Err(Refusal::Invalid(entry)) => entry.problems().map(|(f, p)| (f.name, p)).collect(),
        Ok(_) => Vec::new(),
        Err(other) => panic!("{other:?}"),
    }
}

fn html(form: &Form, entry: &Entry) -> String {
    let stamp = keys().stamp(form, NOW).unwrap_or_else(|e| panic!("{e}"));
    form.html(
        &Page {
            action: "/news",
            class_prefix: "n-",
            submit: "Send",
            stamp: &stamp,
            turnstile_site_key: None,
        },
        entry,
    )
}

#[test]
fn a_checkbox_is_one_optional_box_and_required_means_checked() {
    let field = Field::checkbox("updates", "Send me the news");
    assert_eq!(field.kind, Kind::Checkbox);
    assert!(!field.required);
    assert!(field.required().required);
    assert_eq!(
        problems(send(&AGREE, &[("name", "Uwase")])),
        vec![("terms", Problem::Unchecked)]
    );
    assert!(problems(send(&AGREE, &[("name", "Uwase"), ("terms", "yes")])).is_empty());
    assert!(problems(send(&NEWS, &[("email", "a@example.com")])).is_empty());
}

#[test]
fn lengths_links_and_autocomplete_cannot_be_set_on_a_box() {
    let a = Field::checkbox("a", "A");
    assert_eq!(Form::try_new("f", leak(vec![a])).map(|_| ()), Ok(()));
    assert_eq!(
        Form::try_new("f", leak(vec![a.links(None)])).map(|_| ()),
        Ok(())
    );
    for wrong in [
        a.chars(0, 3).chars(1, 3),
        a.chars(0, 200),
        a.links(Some(2)),
        a.autocomplete("off"),
        Field { min_chars: 1, ..a },
    ] {
        assert_eq!(
            Form::try_new("f", leak(vec![wrong])),
            Err(DefinitionError::Checkbox),
            "{wrong:?}"
        );
    }
    // Another kind cannot pass for a box with the lengths of a box.
    assert!(Form::try_new("f", leak(vec![Field::line("a", "A").chars(0, 3)])).is_ok());
}

#[test]
fn absent_is_no_yes_is_yes_and_every_other_value_is_refused() {
    let email = ("email", "a@example.com");
    let no = send(&NEWS, &[email]).unwrap_or_else(|r| panic!("{r:?}"));
    assert!(!no.values().checked("updates"));
    let yes = send(&NEWS, &[email, ("updates", "yes")]).unwrap_or_else(|r| panic!("{r:?}"));
    assert!(yes.values().checked("updates"));
    for other in [
        "", "on", "YES", " yes", "yes ", "yes\n", "true", "1", "yess",
    ] {
        assert_eq!(
            problems(send(&NEWS, &[email, ("updates", other)])),
            vec![("updates", Problem::CheckboxValue)],
            "{other:?}"
        );
    }
    let twice = send(&NEWS, &[email, ("updates", "yes"), ("updates", "yes")]);
    assert!(matches!(twice, Err(Refusal::Malformed)));
}

#[test]
fn the_checked_value_is_a_bool_only_for_a_checked_box() {
    let answer = send(&AGREE, &[("name", "yes"), ("terms", "yes")]);
    let accepted = answer.unwrap_or_else(|r| panic!("{r:?}"));
    let values = accepted.values();
    assert!(values.checked("terms"));
    assert!(!values.checked("name"), "a line that holds yes is no box");
    assert!(!values.checked("missing"));
}

#[test]
fn a_new_page_never_has_a_checked_box() {
    let page = html(&NEWS, &Entry::new(&NEWS));
    assert!(!page.contains("checked"), "{page}");
    assert!(
        page.contains(
            "<div class=\"n-field\"><input type=\"checkbox\" id=\"news-updates\" name=\"updates\" \
         class=\"n-control\" aria-describedby=\"news-updates-hint\" value=\"yes\">\
         <label class=\"n-label\" for=\"news-updates\">Send me the news \
         <span class=\"n-optional\">(optional)</span></label>\
         <p class=\"n-hint\" id=\"news-updates-hint\">About once a month.</p></div>"
        ),
        "{page}"
    );
}

#[test]
fn after_a_refusal_the_box_keeps_what_the_person_chose() {
    let refused = |fields: &[(&str, &str)]| match send(&NEWS, fields) {
        Err(Refusal::Invalid(entry)) => html(&NEWS, &entry),
        other => panic!("{other:?}"),
    };
    let checked = refused(&[("email", "nope"), ("updates", "yes")]);
    assert!(checked.contains("value=\"yes\" checked>"), "{checked}");
    let unchecked = refused(&[("email", "nope")]);
    assert!(!unchecked.contains("checked"), "{unchecked}");
    // A value that the crate never writes is not a choice of the person.
    let other = refused(&[("email", "a@example.com"), ("updates", "on")]);
    assert!(!other.contains(" checked"), "{other}");
}

#[test]
fn the_problem_of_a_box_is_tied_to_it_and_gets_the_focus() {
    let Err(Refusal::Invalid(entry)) = send(&AGREE, &[("name", "Uwase")]) else {
        panic!("invalid");
    };
    let page = html(&AGREE, &entry);
    assert!(page.contains(
        "<input type=\"checkbox\" id=\"agree-terms\" name=\"terms\" class=\"n-control\" required \
         aria-describedby=\"agree-terms-error\" aria-invalid=\"true\" autofocus value=\"yes\">\
         <label class=\"n-label\" for=\"agree-terms\">I accept the terms</label>\
         <p class=\"n-error\" id=\"agree-terms-error\">Check this box to continue.</p>"
    ), "{page}");
    assert_eq!(page.matches("autofocus").count(), 1);
    assert_eq!(Problem::Unchecked.text(), "Check this box to continue.");
    assert_eq!(
        Problem::CheckboxValue.text(),
        "This box sent a value that is not valid. Check it again, or leave it unchecked."
    );
}

#[test]
fn the_body_and_value_limits_count_the_box() {
    const ONE: Form = Form::new("one", &[Field::line("a", "A").chars(0, 10)]);
    const TWO: Form = Form::new(
        "two",
        &[
            Field::line("a", "A").chars(0, 10),
            Field::checkbox("updates", "U"),
        ],
    );
    // "updates=yes&", each byte of the value as %XX at most.
    assert_eq!(
        TWO.max_body_bytes() - ONE.max_body_bytes(),
        "updates".len() + 2 + 3 * 12
    );
    assert_eq!(TWO.max_value_bytes() - ONE.max_value_bytes(), 3 * 4);
}
