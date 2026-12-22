//! The one rule for host display text (sender name and subject): no line
//! or paragraph separator, no zero-width space, word joiner, invisible
//! operator, soft hyphen or byte order mark, and no bidi embedding,
//! override, isolate or Arabic letter mark. The joiners and the direction
//! marks stay, because real languages and emoji need them.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{InvalidInput, MailConfig, MailpitConfig, Message};
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN};

/// U+2028, U+2029, U+200B, U+FEFF, U+202A to U+202E, U+2066 to U+2069,
/// and (review 19c L3) U+00AD, U+061C, U+180E, U+2060 to U+2064.
const REFUSED: [char; 21] = [
    '\u{2028}', '\u{2029}', '\u{200B}', '\u{FEFF}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
    '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{00AD}', '\u{061C}', '\u{180E}',
    '\u{2060}', '\u{2061}', '\u{2062}', '\u{2063}', '\u{2064}',
];

/// Text that the rule keeps: the joiners U+200C and U+200D, the marks
/// U+200E and U+200F, an emoji sequence, and `<`, `@` and quotes, which go
/// in a JSON field.
const KEPT: [&str; 6] = [
    "می\u{200C}خواهم",
    "क्\u{200D}ष",
    "Acme \u{200E}(EN)",
    "שלום \u{200F}Acme",
    "Team \u{1F469}\u{200D}\u{1F4BB}",
    "Acme <admin@bank.example>, \"x\"",
];

fn subject(text: &str) -> Result<Message, InvalidInput> {
    Message::new("sign-in:1", RECIPIENT, text, "body", None)
}

fn sender_name_ok(name: &str) -> [bool; 2] {
    let zepto = MailConfig::new(TOKEN, SENDER, NAMESPACE).unwrap();
    let pit = MailpitConfig::new("http://127.0.0.1:8025", SENDER, NAMESPACE).unwrap();
    [
        zepto.with_sender_name(name).is_ok(),
        pit.with_sender_name(name).is_ok(),
    ]
}

#[test]
fn the_sender_name_refuses_bidi_zero_width_and_separator_characters() {
    for c in REFUSED {
        let name = format!("Ac{c}me");
        assert_eq!(
            sender_name_ok(&name),
            [false, false],
            "U+{:04X}",
            u32::from(c)
        );
    }
}

#[test]
fn the_subject_refuses_bidi_zero_width_and_separator_characters() {
    for c in REFUSED {
        let text = format!("Sign in to A{c}B");
        assert_eq!(
            subject(&text).err(),
            Some(InvalidInput::Subject),
            "U+{:04X}",
            u32::from(c)
        );
    }
}

#[test]
fn joiners_marks_emoji_and_markup_characters_stay() {
    for text in KEPT {
        assert_eq!(sender_name_ok(text), [true, true], "{text}");
        assert!(subject(text).is_ok(), "{text}");
    }
}
