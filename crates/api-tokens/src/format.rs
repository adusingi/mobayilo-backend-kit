//! The token format: a host prefix and 32 base64url characters.

use crate::digest::{PresentedToken, of_text};
use crate::{Error, HINT_CHARS, SECRET_CHARS, base64url};

/// The longest prefix, in bytes.
pub const MAX_PREFIX_BYTES: usize = 32;
/// Random bytes in a new token: 192 bits, 32 base64url characters.
const RANDOM_BYTES: usize = 24;

/// The format of the tokens of one app: a prefix that names the app and
/// the kind of key (for example `app_live_`), so that people and secret
/// scanners can tell a leaked token, and [`crate::SECRET_CHARS`] base64url
/// characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenFormat {
    prefix: String,
}

impl TokenFormat {
    /// A format with `prefix`: 1 to [`MAX_PREFIX_BYTES`] bytes of `a`–`z`,
    /// `0`–`9` and `_`. End it with `_` so that it reads apart from the
    /// secret. Anything else is [`Error::InvalidPrefix`].
    pub fn new(prefix: &str) -> Result<Self, Error> {
        let allowed =
            |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_';
        let fits = (1..=MAX_PREFIX_BYTES).contains(&prefix.len());
        if !fits || !prefix.as_bytes().iter().all(allowed) {
            return Err(Error::InvalidPrefix);
        }
        Ok(Self {
            prefix: prefix.to_owned(),
        })
    }

    /// The prefix.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The exact length of a token of this format, in bytes.
    pub fn token_len(&self) -> usize {
        self.prefix.len() + SECRET_CHARS
    }

    /// A new token from 24 bytes of the platform random source
    /// (`getrandom`; `crypto.getRandomValues` on a Worker).
    pub fn generate(&self) -> Result<NewToken, Error> {
        let mut bytes = [0_u8; RANDOM_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
        let text = format!("{}{}", self.prefix, base64url::encode(&bytes));
        let hint = Hint(text[..self.prefix.len() + HINT_CHARS].to_owned());
        Ok(NewToken {
            digest: of_text(&text),
            text,
            hint,
        })
    }

    /// Checks the shape of a presented token, then hashes it. The length is
    /// checked first, so a long input costs nothing. Anything but the
    /// prefix and exactly [`crate::SECRET_CHARS`] base64url characters is
    /// [`Error::MalformedToken`], before any hash or database lookup.
    pub fn parse(&self, text: &str) -> Result<PresentedToken, Error> {
        if text.len() != self.token_len() {
            return Err(Error::MalformedToken);
        }
        let secret = text
            .strip_prefix(self.prefix.as_str())
            .ok_or(Error::MalformedToken)?;
        if !secret.bytes().all(base64url::is_char) {
            return Err(Error::MalformedToken);
        }
        Ok(PresentedToken {
            digest: of_text(text),
        })
    }

    /// The display hint of an imported token: the prefix and at most
    /// [`crate::HINT_CHARS`] characters of its secret, as the other system
    /// shows it (the prefix alone when it kept none).
    pub fn hint(&self, shown: &str) -> Result<Hint, Error> {
        let secret = shown
            .strip_prefix(self.prefix.as_str())
            .ok_or(Error::InvalidInput)?;
        if secret.len() > HINT_CHARS || !secret.bytes().all(base64url::is_char) {
            return Err(Error::InvalidInput);
        }
        Ok(Hint(shown.to_owned()))
    }
}

/// The display hint of a token: its prefix and first characters, so that
/// a person can tell tokens apart in a list. It reveals 24 of the 192
/// random bits. It deliberately has no `Debug`.
pub struct Hint(String);

impl Hint {
    /// The hint text, for example `app_live_Zm9v`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A token that was just made. Store it with [`crate::sql::create`], then
/// show it once with [`NewToken::reveal`]: the database keeps only its
/// digest, so nobody can show it again. It deliberately has no `Debug`,
/// `Display`, `Clone` or serialization.
pub struct NewToken {
    pub(crate) text: String,
    pub(crate) digest: [u8; 32],
    pub(crate) hint: Hint,
}

impl NewToken {
    /// The full token text, prefix included. Call it only to show the token
    /// to its owner, after the create statement succeeded; never log it.
    pub fn reveal(&self) -> &str {
        &self.text
    }

    /// The display hint, the same text that the database stores.
    pub fn hint(&self) -> &Hint {
        &self.hint
    }
}
