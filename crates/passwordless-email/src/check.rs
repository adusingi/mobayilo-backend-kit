//! Input checks and HTML escaping that both renderers share.

use crate::{Branding, InvalidInput, MAX_BRAND_BYTES, MAX_EXPIRES_SECONDS, MAX_URL_BYTES};
use url::Url;

fn https(value: &str) -> Result<Url, InvalidInput> {
    if value.is_empty()
        || value.len() > MAX_URL_BYTES
        || value.chars().any(|c| c.is_control() || c.is_whitespace())
        || value.contains('\\')
    {
        return Err(InvalidInput);
    }
    let url = Url::parse(value).map_err(|_| InvalidInput)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(InvalidInput);
    }
    Ok(url)
}

fn valid_brand(brand: &Branding<'_>) -> bool {
    !brand.name.trim().is_empty()
        && brand.name.len() <= MAX_BRAND_BYTES
        && display_text(brand.name)
        && brand.accent.len() == 6
        && brand.accent.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The one rule for host display text (the brand, which is also in the
/// subject): no control character, no U+2028 or U+2029, no invisible
/// character (U+00AD, U+180E, U+200B, U+2060 to U+2064, U+FEFF), no Arabic
/// letter mark U+061C, and no bidi embedding, override or isolate (U+202A
/// to U+202E, U+2066 to U+2069); since review 20 (L4) the Hangul fillers
/// (U+115F, U+1160, U+3164, U+FFA0), U+206A to U+206F, U+FFF9 to U+FFFB,
/// the Braille blank U+2800 and the tags U+E0000 to U+E007F. It is the rule
/// of `mail_delivery::is_display_text`; a test of `mail-delivery` keeps the
/// two equal for every character. The joiners U+200C and U+200D and the
/// marks U+200E and U+200F stay: real languages and emoji sequences need
/// them. The HTML escapes the rest. The rule is a list, not a look-alike
/// check.
fn display_text(value: &str) -> bool {
    !value.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '\u{2028}'
                    | '\u{2029}'
                    | '\u{00AD}'
                    | '\u{061C}'
                    | '\u{180E}'
                    | '\u{200B}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{FEFF}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{115F}'
                    | '\u{1160}'
                    | '\u{3164}'
                    | '\u{FFA0}'
                    | '\u{206A}'..='\u{206F}'
                    | '\u{FFF9}'..='\u{FFFB}'
                    | '\u{2800}'
                    | '\u{E0000}'..='\u{E007F}'
            )
    })
}

/// Checks everything except the code, and returns the parsed link: HTTPS
/// on the caller's configured origin, a valid brand and a bounded lifetime.
pub(crate) fn link(
    brand: &Branding<'_>,
    origin: &str,
    url: &str,
    expires_seconds: u32,
) -> Result<Url, InvalidInput> {
    let origin = https(origin)?;
    let url = https(url)?;
    if origin.path() != "/"
        || origin.query().is_some()
        || origin.origin() != url.origin()
        || !valid_brand(brand)
        || !(1..=MAX_EXPIRES_SECONDS).contains(&expires_seconds)
    {
        return Err(InvalidInput);
    }
    Ok(url)
}

/// Six ASCII digits.
pub(crate) fn code(code: &str) -> Result<(), InvalidInput> {
    if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        Err(InvalidInput)
    }
}

/// Escapes text for HTML element content and double-quoted attributes.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
