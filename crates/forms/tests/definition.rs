//! The definition of a form: a wrong one fails in one test call
//! (`Form::try_new`), and at build time when it is a `const` (the doc test
//! of `Form`).

use forms::{Choice, DefinitionError, Field, Form};

fn leak(fields: Vec<Field>) -> &'static [Field] {
    Box::leak(fields.into_boxed_slice())
}

#[test]
fn a_good_definition_passes() {
    const GOOD: Form = Form::new(
        "contact-us_2",
        &[
            Field::line("name", "Name").required().chars(2, 80),
            Field::choice(
                "kind",
                "Kind",
                &[Choice {
                    value: "a",
                    label: "A",
                }],
            ),
            Field::hidden("ref"),
        ],
    );
    assert_eq!(Form::try_new(GOOD.name(), GOOD.fields()), Ok(GOOD));
    assert_eq!(GOOD.fields().len(), 3);
    assert_eq!(GOOD.field("kind").map(|f| f.name), Some("kind"));
}

#[test]
fn each_wrong_definition_is_refused() {
    static CHOICES_TWICE: [Choice; 2] = [
        Choice {
            value: "x",
            label: "X",
        },
        Choice {
            value: "x",
            label: "Y",
        },
    ];
    static EMPTY_VALUE: [Choice; 1] = [Choice {
        value: "",
        label: "X",
    }];
    let a = Field::line("a", "A");
    let cases = [
        ("Contact", vec![a], DefinitionError::FormName),
        ("", vec![a], DefinitionError::FormName),
        (
            "a-very-long-form-name-of-33-bytes",
            vec![a],
            DefinitionError::FormName,
        ),
        ("f", vec![], DefinitionError::FieldCount),
        ("f", vec![a; 33], DefinitionError::FieldCount),
        (
            "f",
            vec![a, Field::line("a", "B")],
            DefinitionError::RepeatedName,
        ),
        (
            "f",
            vec![Field::line("Name", "A")],
            DefinitionError::FieldName,
        ),
        (
            "f",
            vec![Field::line("a-b", "A")],
            DefinitionError::FieldName,
        ),
        (
            "f",
            vec![Field::line("form_stamp", "A")],
            DefinitionError::FieldName,
        ),
        (
            "f",
            vec![Field::line("extra_details", "A")],
            DefinitionError::FieldName,
        ),
        ("f", vec![Field::line("a", "")], DefinitionError::Label),
        ("f", vec![Field::line("a", "A\nB")], DefinitionError::Label),
        ("f", vec![a.chars(10, 5)], DefinitionError::Lengths),
        ("f", vec![a.chars(0, 0)], DefinitionError::Lengths),
        ("f", vec![a.chars(0, 20_001)], DefinitionError::Lengths),
        (
            "f",
            vec![a.autocomplete("given\nname")],
            DefinitionError::Autocomplete,
        ),
        (
            "f",
            vec![Field::choice("a", "A", &[])],
            DefinitionError::Choices,
        ),
        (
            "f",
            vec![Field::choice("a", "A", &CHOICES_TWICE)],
            DefinitionError::Choices,
        ),
        (
            "f",
            vec![Field::choice("a", "A", &EMPTY_VALUE)],
            DefinitionError::Choices,
        ),
    ];
    for (name, fields, expected) in cases {
        let shown = format!("{name} {fields:?}");
        assert_eq!(Form::try_new(name, leak(fields)), Err(expected), "{shown}");
    }
}

#[test]
fn a_wrong_definition_panics_in_new() {
    let wrong = leak(vec![Field::line("a", "A"), Field::line("a", "A")]);
    let result = std::panic::catch_unwind(|| Form::new("f", wrong));
    assert!(result.is_err());
}

#[test]
fn the_body_limit_covers_every_field_at_its_longest() {
    const ONE: Form = Form::new("one", &[Field::text("t", "T").chars(0, 100)]);
    assert!(ONE.max_body_bytes() >= 100 * 12 + 2_048 * 3 + 111);
    assert!(ONE.max_body_bytes() < 16 * 1024);
}

#[test]
fn the_most_value_bytes_count_four_bytes_for_each_character() {
    const ONE: Form = Form::new(
        "one",
        &[
            Field::text("t", "T").chars(0, 100),
            Field::line("l", "L").chars(0, 20),
        ],
    );
    // A host checks its message size at build time, in one line.
    const _: () = assert!(ONE.max_value_bytes() <= 16 * 1024);
    assert_eq!(ONE.max_value_bytes(), 480);
    // The longest character of UTF-8 has 4 bytes.
    assert_eq!("😀".repeat(120).len(), ONE.max_value_bytes());
}
