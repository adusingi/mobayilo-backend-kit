//! API keys with a readable prefix, stored only as a SHA-256 digest.
//!
//! A token is a host prefix (for example `app_live_`) and 32 base64url
//! characters from 24 random bytes (192 bits). [`TokenFormat::generate`]
//! makes one; the new token is a [`NewToken`], which shows its text only
//! through [`NewToken::reveal`]. [`TokenFormat::parse`] and
//! [`TokenFormat::from_headers`] refuse every other shape before a hash or
//! a database lookup, and give a [`PresentedToken`]: the SHA-256 digest of
//! the full token text, never the text.
//!
//! Only the digest is stored. A plain SHA-256 is safe here only because the
//! token is 192 random bits: nobody can guess it, so a leaked digest cannot
//! be reversed. Never store a password or another human-chosen secret this
//! way.
//!
//! The crate is pure: no I/O and no database dependency. The storage
//! contract for Cloudflare D1 and SQLite is in [`sql`]: the schema, and
//! each statement with its parameters.
//!
//! A token can hold [`Permissions`]: names that the product chooses. The
//! crate stores them and answers [`sql::ActiveToken::allows`]; the host asks
//! before it acts.
//!
//! Secrets and values have no `Debug` and no `Display`, so they cannot
//! reach a log by a format string:
//!
//! ```compile_fail,E0277
//! let new = api_tokens::TokenFormat::new("app_").unwrap().generate().unwrap();
//! println!("{new:?}");
//! ```
//!
//! ```compile_fail,E0277
//! let new = api_tokens::TokenFormat::new("app_").unwrap().generate().unwrap();
//! println!("{new}");
//! ```
//!
//! ```compile_fail,E0277
//! let format = api_tokens::TokenFormat::new("app_").unwrap();
//! let presented = format.parse("app_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA").unwrap();
//! println!("{presented:?}");
//! ```
//!
//! ```compile_fail,E0277
//! let digest = api_tokens::TokenDigest::from_hex(&"0".repeat(64)).unwrap();
//! println!("{digest:?}");
//! ```
//!
//! ```compile_fail,E0277
//! let statement = api_tokens::sql::list("app", "person@example.com").unwrap();
//! println!("{:?}", statement.params()[1]);
//! ```
//!
//! ```compile_fail,E0277
//! fn show(token: &api_tokens::sql::ActiveToken) { println!("{token:?}"); }
//! ```
//!
//! Modules: `base64url` encodes the random bytes, `format` makes and parses
//! tokens, `digest` holds the stored digest and its constant-time compare,
//! `header` reads the request headers, `permissions` is the set of names that
//! a token holds, `check` validates the host's text
//! and numbers, [`sql`] is the storage contract.

mod base64url;
mod check;
mod digest;
mod format;
mod header;
mod permissions;
pub mod sql;

pub use check::MAX_PERMISSION_BYTES;
pub use digest::{PresentedToken, TokenDigest};
pub use format::{Hint, MAX_PREFIX_BYTES, NewToken, TokenFormat};
pub use permissions::{MAX_PERMISSIONS, Permissions};

/// Characters of a token after its prefix: 24 random bytes in base64url.
pub const SECRET_CHARS: usize = 32;
/// Characters of the secret that the display hint keeps after the prefix.
pub const HINT_CHARS: usize = 4;
/// The longest token name, in bytes of UTF-8.
pub const MAX_NAME_BYTES: usize = 100;
/// Every time that the host passes is Unix **seconds** below this value
/// (10^11, the year 5138). A value in milliseconds is above it and is
/// refused. On a Worker: `Math.floor(Date.now() / 1000)`.
pub const LATEST_UNIX_SECONDS: i64 = 100_000_000_000;

/// Errors of the crate. No variant carries a token, a digest, a principal
/// or another value of the request, so `Debug` and `Display` reveal none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The prefix of a [`TokenFormat`] is not 1 to [`MAX_PREFIX_BYTES`]
    /// bytes of `a`–`z`, `0`–`9` and `_`.
    InvalidPrefix,
    /// A presented token, or the header that carries it, does not have the
    /// exact shape of the format.
    MalformedToken,
    /// `Authorization: Bearer` and `X-API-Key` carry two different tokens.
    TwoTokens,
    /// A digest is not 64 lower-case hexadecimal characters (import), or a
    /// stored digest is not 32 bytes.
    InvalidDigest,
    /// An app, principal, name, permission, hint, id or limit is out of its range.
    InvalidInput,
    /// A time is negative or not below [`LATEST_UNIX_SECONDS`] (for example
    /// milliseconds), or an interval is out of its range.
    InvalidTime,
    /// The operating-system random generator failed.
    Random,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidPrefix => "api token prefix is invalid",
            Self::MalformedToken => "api token is malformed",
            Self::TwoTokens => "request carries two different api tokens",
            Self::InvalidDigest => "api token digest is invalid",
            Self::InvalidInput => "api token input is invalid",
            Self::InvalidTime => "api token time is invalid",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
