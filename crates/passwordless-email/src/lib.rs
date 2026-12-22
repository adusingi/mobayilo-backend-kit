//! Pure, bounded passwordless email rendering. No account policy or I/O.
//!
//! The caller owns the trusted application origin, challenge issuance, expiry
//! and atomic consumption. Rendering neither creates nor verifies credentials,
//! and the crate has no framework, database, async runtime, filesystem, SMTP,
//! cryptography or network dependency; `url` is its only dependency.
//!
//! Storage boundary (not implemented here): a host application stores only
//! digests of the code and link, and must consume a challenge with a single
//! atomic conditional write that both checks "unclaimed, unexpired, attempts
//! remaining" and marks it claimed, then rotates the session. PostgreSQL may
//! use a row lock; native SQLite and Cloudflare D1 can use one
//! `UPDATE ... WHERE claimed IS NULL AND expires > ? RETURNING ...` statement
//! (or a D1 batch) without an interactive SQL transaction.

#![forbid(unsafe_code)]

mod check;
mod layout;

use layout::Proof;
use std::fmt;

/// Longest accepted URL or origin, in bytes.
pub const MAX_URL_BYTES: usize = 2048;
/// Longest accepted brand name, in bytes.
pub const MAX_BRAND_BYTES: usize = 80;
/// Longest accepted challenge lifetime.
pub const MAX_EXPIRES_SECONDS: u32 = 3600;

/// The rendered sign-in email.
///
/// The text and HTML bodies contain the sign-in link and, when there is
/// one, the code: bearer credentials. The type deliberately does not
/// implement `Debug`, so it cannot be logged by accident with `{:?}`.
pub struct Email {
    /// `Sign in to <brand name>`; plain text, not escaped.
    pub subject: String,
    /// The plain-text body, with the same content as `html`.
    pub text: String,
    /// The HTML body. All caller input in it is escaped; it has no script,
    /// image, remote resource or tracking.
    pub html: String,
}

/// Brand display only; the application decides which brand it trusts.
pub struct Branding<'a> {
    /// The product name shown in the subject and heading. Not empty, at most
    /// [`MAX_BRAND_BYTES`] bytes, no control character, no U+2028, U+2029,
    /// U+00AD, U+061C, U+180E, U+200B, U+2060 to U+2064 or U+FEFF, and no
    /// bidi embedding, override or isolate (U+202A to U+202E, U+2066 to
    /// U+2069), no blank-looking character (U+115F, U+1160, U+3164, U+FFA0,
    /// U+206A to U+206F, U+FFF9 to U+FFFB, U+2800) and no tag character
    /// (U+E0000 to U+E007F).
    pub name: &'a str,
    /// Six hexadecimal digits, without a leading '#'.
    pub accent: &'a str,
}

/// Bearer-containing inputs: deliberately not Debug.
pub struct SignIn<'a> {
    /// The brand shown in the email.
    pub brand: Branding<'a>,
    /// Trusted configured origin, never derived from an incoming Host header.
    pub origin: &'a str,
    /// The sign-in link; it must be HTTPS on `origin`.
    pub url: &'a str,
    /// Six ASCII digits; leading zeros are significant.
    pub code: &'a str,
    /// Time from challenge issuance, not a fresh window starting at delivery.
    pub expires_seconds: u32,
}

/// The inputs of the link-only email: [`SignIn`] without a code.
/// Bearer-containing: deliberately not Debug.
pub struct LinkOnly<'a> {
    /// The brand shown in the email.
    pub brand: Branding<'a>,
    /// Trusted configured origin, never derived from an incoming Host header.
    pub origin: &'a str,
    /// The sign-in link; it must be HTTPS on `origin`.
    pub url: &'a str,
    /// Time from challenge issuance, not a fresh window starting at delivery.
    pub expires_seconds: u32,
}

/// Fixed category only; never includes invalid input or URL parse diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidInput;

impl fmt::Display for InvalidInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid passwordless email input")
    }
}

impl std::error::Error for InvalidInput {}

/// Validates and renders equivalent text and HTML with the link and the
/// code. Only HTTPS on the caller's configured origin is allowed; raw input
/// is never interpreted as markup. The HTML has no script, image, remote
/// resource or tracking.
pub fn render(input: SignIn<'_>) -> Result<Email, InvalidInput> {
    let url = check::link(&input.brand, input.origin, input.url, input.expires_seconds)?;
    check::code(input.code)?;
    let proof = Proof::Code(input.code);
    Ok(layout::email(
        &input.brand,
        url.as_str(),
        input.expires_seconds,
        proof,
    ))
}

/// Validates and renders the link-only sign-in email: the same checks, look
/// and escaping as [`render`], without a code. The text says that the email
/// has only a link, and no part of it speaks of a code. Use it when the
/// challenge compares no code guesses (for example
/// `passwordless_auth`'s `Delivery::secrets().code()` is `None`).
pub fn render_link_only(input: LinkOnly<'_>) -> Result<Email, InvalidInput> {
    let url = check::link(&input.brand, input.origin, input.url, input.expires_seconds)?;
    let proof = Proof::LinkOnly;
    Ok(layout::email(
        &input.brand,
        url.as_str(),
        input.expires_seconds,
        proof,
    ))
}

#[cfg(test)]
mod tests;
