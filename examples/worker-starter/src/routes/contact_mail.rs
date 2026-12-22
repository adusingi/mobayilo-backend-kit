//! The email of one contact send: the name and the address first, then a
//! separator line, then the visitor's text last, so nothing that the
//! visitor typed can come after it. The build fails when the longest
//! values cannot fit in one message of `mail-delivery`.

use super::contact::CONTACT;
use crate::config::{encode_hex, random_bytes};
use forms::Accepted;
use mail_delivery::{MAX_MESSAGE_BYTES, MAX_SENDER_NAME_BYTES, Message, clean_display_text};

const INTRO: &str = "A visitor sent this message with the contact form.\n";
/// The line before the visitor's text. Everything below it is visitor
/// text, which can imitate any line (also this one).
const SEPARATOR: &str = "\n----- The message (the visitor's own text) -----\n";
const SUBJECT: &str = "Contact form: ";
/// The longest shown name in the subject, in bytes.
const SHOWN_NAME_BYTES: usize = 80;
/// An address of `mail-delivery` has at most 254 bytes.
const ADDRESS_BYTES: usize = 254;

/// The most bytes of one contact message, as `mail-delivery` counts them:
/// the values; the reply-to (counted again, at 4 bytes a character); the
/// sender, its name and the inbox; the id; the subject; the fixed text.
const MOST_BYTES: usize = CONTACT.max_value_bytes()
    + 254 * 4
    + ADDRESS_BYTES
    + MAX_SENDER_NAME_BYTES
    + ADDRESS_BYTES
    + "contact:".len()
    + 32
    + SUBJECT.len()
    + SHOWN_NAME_BYTES
    + INTRO.len()
    + "Name: \nEmail (reply-to): \n".len()
    + SEPARATOR.len()
    + 1;
const _: () = assert!(MOST_BYTES <= MAX_MESSAGE_BYTES - 64);

/// The message to `inbox`, with the visitor's address as reply-to. The
/// name in the subject passes the display rule of `mail-delivery`.
pub fn message(accepted: &Accepted, inbox: &str) -> Option<Message> {
    let values = accepted.values();
    let (name, email, text) = (
        values.get("name")?,
        values.get("email")?,
        values.get("message")?,
    );
    let shown = clean_display_text(name, SHOWN_NAME_BYTES);
    let shown = if shown.is_empty() {
        "a visitor"
    } else {
        &shown
    };
    let id = format!("contact:{}", encode_hex(&random_bytes().ok()?[..16]));
    let body = format!("{INTRO}Name: {name}\nEmail (reply-to): {email}\n{SEPARATOR}{text}\n");
    Message::new(id, inbox, format!("{SUBJECT}{shown}"), body, None)
        .and_then(|message| message.with_reply_to(email))
        .ok()
}
