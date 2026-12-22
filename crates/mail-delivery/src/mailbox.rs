//! Mailbox and opaque identifier checks. They accept only canonical ASCII
//! values and reject synthetic domains, so a production send never targets
//! `localhost`, `.test` or `.invalid`.

pub(crate) fn bounded_opaque(value: &str, maximum: usize) -> bool {
    (1..=maximum).contains(&value.len())
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'.' | b':' | b'_' | b'-')
        })
}

/// A display name: 1 to `maximum` bytes, no leading or trailing space, no
/// control character and no line or paragraph separator, so it can never
/// break a header line.
pub(crate) fn display_name(value: &str, maximum: usize) -> bool {
    (1..=maximum).contains(&value.len())
        && value == value.trim()
        && !value
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

pub(crate) fn canonical_production_mailbox(value: &str) -> Option<()> {
    if value.len() > 254
        || !value.is_ascii()
        || value != value.trim()
        || value != value.to_lowercase()
    {
        return None;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if local.is_empty()
        || local.len() > 64
        || !local
            .split('.')
            .all(|atom| !atom.is_empty() && atom.bytes().all(atom_byte))
    {
        return None;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    let top = labels.last()?;
    let synthetic = domain == "localhost"
        || domain.ends_with(".localhost")
        || domain.ends_with(".test")
        || domain.ends_with(".invalid");
    (!synthetic
        && labels.len() >= 2
        && labels.iter().all(|label| domain_label(label))
        && top_level(top))
    .then_some(())
}

fn atom_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~-".contains(&byte)
}

fn domain_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    let (Some(first), Some(last)) = (bytes.first(), bytes.last()) else {
        return false;
    };
    bytes.len() <= 63
        && first.is_ascii_alphanumeric()
        && last.is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
}

fn top_level(label: &str) -> bool {
    if let Some(rest) = label.strip_prefix("xn--") {
        return (2..=59).contains(&rest.len())
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    }
    (2..=63).contains(&label.len()) && label.bytes().all(|byte| byte.is_ascii_alphabetic())
}
