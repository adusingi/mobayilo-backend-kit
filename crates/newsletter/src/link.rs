//! The links of the newsletter: the confirmation link and the unsubscribe
//! link, how the crate reads them from a query string, and the values of
//! the headers `List-Unsubscribe` and `List-Unsubscribe-Post`.
//!
//! A link is `<page URL>?t=<token>`. The page (`GET`) and its button
//! (`POST`) use the same URL, so the button is
//! `<form method="post">` without `action`, and the token never goes into
//! a form field. Other query fields (for example tracking fields that a
//! mail service adds) are ignored; a second `t` makes the link invalid.

use crate::keys::{NewsletterKeys, TOKEN_BYTES};
use crate::subscription::check_list;
use crate::{Error, sql::MAX_ID};
use url::Url;

/// The name of the query field of the token in both links.
pub const TOKEN_FIELD: &str = "t";
/// The longest page URL, in bytes.
pub const MAX_URL_BYTES: usize = 2048;
/// The value of the header `List-Unsubscribe-Post` (RFC 8058, section 3).
pub const LIST_UNSUBSCRIBE_POST: &str = "List-Unsubscribe=One-Click";

/// A checked page URL: HTTPS with a host, no user, no query, no fragment.
pub(crate) fn page_url(value: &str) -> Result<Url, Error> {
    if value.is_empty()
        || value.len() > MAX_URL_BYTES
        || value.chars().any(|c| c.is_control() || c.is_whitespace())
        || value.contains('\\')
    {
        return Err(Error::InvalidEmailInput);
    }
    let url = Url::parse(value).map_err(|_| Error::InvalidEmailInput)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::InvalidEmailInput);
    }
    Ok(url)
}

/// `page` with the token field: `<page>?t=<token>`.
pub(crate) fn with_token(page: &Url, token: &str) -> String {
    format!("{page}?{TOKEN_FIELD}={token}")
}

/// The one value of [`TOKEN_FIELD`] in `query` (with or without the `?`).
fn token_field(query: &str) -> Result<&str, Error> {
    let query = query.strip_prefix('?').unwrap_or(query);
    let mut found = None;
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == TOKEN_FIELD {
            if found.is_some() {
                return Err(Error::InvalidLink);
            }
            found = Some(value);
        }
    }
    found.ok_or(Error::InvalidLink)
}

/// The confirmation link of a request: the token from the query string.
/// Reading it changes nothing. Deliberately without `Debug`.
pub struct ConfirmLink {
    pub(crate) token: [u8; TOKEN_BYTES],
}

impl ConfirmLink {
    /// Reads the token of the confirm page from the raw query string, for
    /// the `GET` (the page) and for the `POST` (its button).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLink`] when the field is missing, repeated, or not 64
    /// lowercase hexadecimal characters. Show the page "This link does not
    /// work".
    pub fn read(query: &str) -> Result<Self, Error> {
        let token = decode_hex(token_field(query)?).ok_or(Error::InvalidLink)?;
        Ok(Self { token })
    }
}

/// A checked unsubscribe link: the subscriber id with a valid signature
/// for the list. Deliberately without `Debug`.
pub struct UnsubscribeLink {
    pub(crate) list: String,
    pub(crate) id: i64,
}

impl UnsubscribeLink {
    /// Reads and checks the token of an unsubscribe link from the raw query
    /// string, for the `GET` (the page) and for the `POST` (its button, or
    /// the one-click `POST` of a mail client). The signature is compared in
    /// constant time. Reading it changes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidList`] for a bad list name; [`Error::InvalidLink`]
    /// when the field is missing, repeated or malformed, or the signature
    /// is not the one of this id and this list under these keys.
    pub fn read(keys: &NewsletterKeys, list: &str, query: &str) -> Result<Self, Error> {
        check_list(list)?;
        let (id, mac) = token_field(query)?
            .split_once('.')
            .ok_or(Error::InvalidLink)?;
        let id = decimal_id(id).ok_or(Error::InvalidLink)?;
        let mac = decode_hex(mac).ok_or(Error::InvalidLink)?;
        if !keys.unsubscribe_matches(list, id, &mac) {
            return Err(Error::InvalidLink);
        }
        Ok(Self {
            list: list.to_owned(),
            id,
        })
    }
}

impl NewsletterKeys {
    /// The unsubscribe link of subscriber `id` (the `id` column) of `list`:
    /// `<page_url>?t=<id>.<signature>`. Put it in each newsletter email and
    /// in [`unsubscribe_headers`]. It holds no address and no expiry, so it
    /// works for as long as the master key stays the same.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidList`]; [`Error::InvalidPolicy`] for an id outside 1
    /// to [`MAX_ID`]; [`Error::InvalidEmailInput`] when `page_url` is not
    /// HTTPS with a host and without user, query or fragment.
    pub fn unsubscribe_url(&self, list: &str, id: i64, page_url: &str) -> Result<String, Error> {
        check_list(list)?;
        if !(1..=MAX_ID).contains(&id) {
            return Err(Error::InvalidPolicy);
        }
        let page = self::page_url(page_url)?;
        let token = format!("{id}.{}", hex(&self.unsubscribe_mac(list, id)));
        Ok(with_token(&page, &token))
    }
}

/// The values of the two headers of one-click unsubscribe (RFC 8058).
/// Deliberately without `Debug`: the URL holds the unsubscribe token.
pub struct UnsubscribeHeaders {
    /// The value of `List-Unsubscribe`: `<URL>`.
    pub list_unsubscribe: String,
    /// The value of `List-Unsubscribe-Post`: [`LIST_UNSUBSCRIBE_POST`].
    pub list_unsubscribe_post: &'static str,
}

/// The headers for an unsubscribe link of
/// [`NewsletterKeys::unsubscribe_url`]. The DKIM signature of the email
/// must cover both headers (RFC 8058, section 4).
///
/// # Errors
///
/// [`Error::InvalidEmailInput`] when `url` is not an HTTPS URL of at most
/// [`MAX_URL_BYTES`] bytes, without `<`, `>`, white space or a control
/// character.
pub fn unsubscribe_headers(url: &str) -> Result<UnsubscribeHeaders, Error> {
    let parsed = Url::parse(url).map_err(|_| Error::InvalidEmailInput)?;
    if url.len() > MAX_URL_BYTES
        || parsed.scheme() != "https"
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
        || url.contains(['<', '>', ','])
    {
        return Err(Error::InvalidEmailInput);
    }
    Ok(UnsubscribeHeaders {
        list_unsubscribe: format!("<{url}>"),
        list_unsubscribe_post: LIST_UNSUBSCRIBE_POST,
    })
}

/// An id in canonical decimal: 1 to [`MAX_ID`], no sign, no leading zero.
fn decimal_id(text: &str) -> Option<i64> {
    if text.is_empty() || text.len() > 16 || text.starts_with('0') {
        return None;
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|id| (1..=MAX_ID).contains(id))
}

/// `bytes` as lowercase hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0F)]));
    }
    out
}

/// Exactly 32 bytes of lowercase hexadecimal; anything else is `None`.
fn decode_hex(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0_u8; 32];
    for (byte, pair) in out.iter_mut().zip(bytes.as_chunks::<2>().0) {
        *byte = (digit(pair[0])? << 4) | digit(pair[1])?;
    }
    Some(out)
}

fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}
