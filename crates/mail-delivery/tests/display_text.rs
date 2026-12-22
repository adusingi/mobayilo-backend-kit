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

#[test]
fn the_public_check_is_the_rule_of_the_subject_and_the_sender_name() {
    for c in REFUSED
        .into_iter()
        .chain(['\n', '\r', '\t', '\u{0}', '\u{7F}'])
    {
        let text = format!("A{c}B");
        assert!(
            !mail_delivery::is_display_text(&text),
            "U+{:04X}",
            u32::from(c)
        );
    }
    for text in KEPT {
        assert!(mail_delivery::is_display_text(text), "{text}");
    }
    assert!(mail_delivery::is_display_text(""));
}

#[test]
fn clean_removes_what_the_rule_refuses_and_trims() {
    let clean = |text: &str| mail_delivery::clean_display_text(text, 80);
    for c in REFUSED {
        assert_eq!(clean(&format!("Ac{c}me")), "Acme", "U+{:04X}", u32::from(c));
    }
    assert_eq!(clean(" Acme\r\nTeam\t"), "AcmeTeam");
    assert_eq!(clean("\u{202E} Acme \u{2066}"), "Acme");
    for text in KEPT {
        assert_eq!(clean(text), text);
    }
    assert_eq!(clean("\u{200B}\u{FEFF} \n"), "");
}

#[test]
fn clean_limits_the_length_at_a_character_boundary() {
    // "é" is 2 bytes: 3 of them do not fit in 5 bytes.
    assert_eq!(mail_delivery::clean_display_text("ééé", 5), "éé");
    assert_eq!(mail_delivery::clean_display_text("abc", 0), "");
    // The cut leaves no space at the end.
    assert_eq!(mail_delivery::clean_display_text("ab cd", 3), "ab");
    let long = "x".repeat(200);
    let cleaned = mail_delivery::clean_display_text(&long, mail_delivery::MAX_SENDER_NAME_BYTES);
    assert_eq!(cleaned.len(), mail_delivery::MAX_SENDER_NAME_BYTES);
}

#[test]
fn a_cleaned_name_is_a_valid_sender_name_and_subject() {
    let max = mail_delivery::MAX_SENDER_NAME_BYTES;
    for text in [
        " Ac\u{202E}me\u{0}\n Team ",
        "\u{1F469}\u{200D}\u{1F4BB} Team",
        &"é".repeat(100),
        &format!("{} x", "a".repeat(max - 1)),
    ] {
        let cleaned = mail_delivery::clean_display_text(text, max);
        assert!(mail_delivery::is_display_text(&cleaned));
        assert_eq!(sender_name_ok(&cleaned), [true, true], "{cleaned:?}");
        assert!(subject(&cleaned).is_ok(), "{cleaned:?}");
    }
}

/// Review 20, L4: characters that show as nothing (the Hangul fillers, the
/// deprecated format characters U+206A to U+206F, the interlinear
/// annotations U+FFF9 to U+FFFB, the Braille blank U+2800) and the tag
/// characters U+E0000 to U+E007F.
const INVISIBLE: [char; 17] = [
    '\u{115F}',
    '\u{1160}',
    '\u{3164}',
    '\u{FFA0}',
    '\u{206A}',
    '\u{206B}',
    '\u{206C}',
    '\u{206D}',
    '\u{206E}',
    '\u{206F}',
    '\u{FFF9}',
    '\u{FFFA}',
    '\u{FFFB}',
    '\u{2800}',
    '\u{E0000}',
    '\u{E0041}',
    '\u{E007F}',
];

#[test]
fn l4_blank_looking_and_tag_characters_are_refused_and_removed() {
    for c in INVISIBLE {
        let text = format!("Ac{c}me");
        let code = u32::from(c);
        assert!(!mail_delivery::is_display_text(&text), "U+{code:04X}");
        assert_eq!(sender_name_ok(&text), [false, false], "U+{code:04X}");
        assert_eq!(
            subject(&text).err(),
            Some(InvalidInput::Subject),
            "U+{code:04X}"
        );
        assert_eq!(
            mail_delivery::clean_display_text(&text, 80),
            "Acme",
            "U+{code:04X}"
        );
    }
    // A name of only fillers is empty after the cleaning, so it is no sender name.
    assert_eq!(
        mail_delivery::clean_display_text("\u{3164}\u{3164}", 80),
        ""
    );
}

#[test]
fn l4_the_flags_of_england_scotland_and_wales_are_refused() {
    // U+1F3F4 and tag letters: the tags are what the rule refuses; the
    // black flag stays after the cleaning.
    let england = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";
    assert!(!mail_delivery::is_display_text(england));
    assert_eq!(mail_delivery::clean_display_text(england, 80), "\u{1F3F4}");
    // Other flags are regional indicator pairs, without tags: they stay.
    assert!(mail_delivery::is_display_text("Team \u{1F1EF}\u{1F1F5}"));
}
