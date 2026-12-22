//! The signed stamp: a hidden value with the time when the page was made,
//! a random number, and an HMAC-SHA256 bound to the form name.
//!
//! Text: `1.<issued_at>.<nonce>.<mac>`, with `issued_at` in Unix seconds,
//! `nonce` 16 random bytes and `mac` 32 bytes, both in lowercase
//! hexadecimal: at most 111 bytes. The MAC covers the form name, the time
//! and the nonce, so a changed stamp, or the stamp of another form, does
//! not verify. The digest of the nonce makes one send per stamp
//! ([`crate::sql::RECORD_SEND`]).

use crate::keys::FormKeys;
use crate::{Error, Form, check_time, hex};
use hmac::Mac;

/// The default shortest time from the page to the send, in seconds.
pub const DEFAULT_MIN_AGE_SECONDS: u32 = 3;
/// The default longest time from the page to the send, in seconds (24 h).
pub const DEFAULT_MAX_AGE_SECONDS: u32 = 86_400;
/// The longest time that a policy can allow, in seconds (7 days).
pub const MAX_AGE_LIMIT_SECONDS: u32 = 7 * 86_400;
/// The longest stamp text, in bytes.
pub const MAX_STAMP_BYTES: usize = 111;

const STAMP_DOMAIN: &[u8] = b"forms/stamp/v1\0";
const VERSION: &str = "1";

/// How old a stamp must be, and can be, when the form comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StampPolicy {
    min_age: u32,
    max_age: u32,
}

impl StampPolicy {
    /// 3 seconds to 24 hours.
    pub const DEFAULT: Self = Self {
        min_age: DEFAULT_MIN_AGE_SECONDS,
        max_age: DEFAULT_MAX_AGE_SECONDS,
    };

    /// A send is refused when it comes less than `min_age_seconds` or more
    /// than `max_age_seconds` after the page was made.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidPolicy`] unless `min_age_seconds < max_age_seconds
    /// <= MAX_AGE_LIMIT_SECONDS`.
    pub const fn new(min_age_seconds: u32, max_age_seconds: u32) -> Result<Self, Error> {
        if min_age_seconds >= max_age_seconds || max_age_seconds > MAX_AGE_LIMIT_SECONDS {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self {
            min_age: min_age_seconds,
            max_age: max_age_seconds,
        })
    }

    /// The shortest age, in seconds.
    pub const fn min_age_seconds(&self) -> u32 {
        self.min_age
    }

    /// The longest age, in seconds.
    pub const fn max_age_seconds(&self) -> u32 {
        self.max_age
    }
}

impl Default for StampPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A new stamp for one page. Deliberately without `Debug` and `Display`;
/// put [`Stamp::as_str`] in the hidden field (or use
/// [`Form::hidden_fields`]).
pub struct Stamp(String);

impl Stamp {
    /// The text of the hidden field.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the check of a stamp found.
pub(crate) enum StampCheck {
    /// Authentic and of the right age; the nonce identifies it.
    Valid([u8; 16]),
    /// Missing, malformed, changed, or of another form.
    Invalid,
    /// Authentic, but younger than the shortest age.
    TooFast,
    /// Authentic, but older than the longest age.
    TooOld,
}

impl FormKeys {
    /// A new stamp for a page of `form`, made at `now` (Unix seconds).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidTime`] when `now` is not Unix seconds;
    /// [`Error::Random`] when the random source failed.
    pub fn stamp(&self, form: &Form, now: i64) -> Result<Stamp, Error> {
        check_time(now)?;
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce).map_err(|_| Error::Random)?;
        Ok(self.stamp_with(form.name(), now, nonce))
    }

    /// The stamp of `form` at `issued_at` with `nonce`.
    pub(crate) fn stamp_with(&self, form: &str, issued_at: i64, nonce: [u8; 16]) -> Stamp {
        let mac = self
            .stamp_mac(form, issued_at, &nonce)
            .finalize()
            .into_bytes();
        Stamp(format!(
            "{VERSION}.{issued_at}.{}.{}",
            hex::encode(&nonce),
            hex::encode(&mac)
        ))
    }

    fn stamp_mac(&self, form: &str, issued_at: i64, nonce: &[u8; 16]) -> crate::keys::HmacSha256 {
        let mut mac = self.stamp.clone();
        mac.update(STAMP_DOMAIN);
        mac.update(&(form.len() as u64).to_be_bytes());
        mac.update(form.as_bytes());
        mac.update(&issued_at.to_be_bytes());
        mac.update(nonce);
        mac
    }

    /// Checks `text` for `form` at `now`. The MAC is checked first and in
    /// constant time, so the time in the text is trusted only when it is
    /// authentic.
    pub(crate) fn check_stamp(
        &self,
        form: &str,
        text: &str,
        now: i64,
        policy: StampPolicy,
    ) -> StampCheck {
        let Some((issued_at, nonce, mac)) = parse(text) else {
            return StampCheck::Invalid;
        };
        if self
            .stamp_mac(form, issued_at, &nonce)
            .verify_slice(&mac)
            .is_err()
        {
            return StampCheck::Invalid;
        }
        let age = now.saturating_sub(issued_at);
        if age < i64::from(policy.min_age) {
            StampCheck::TooFast
        } else if age > i64::from(policy.max_age) {
            StampCheck::TooOld
        } else {
            StampCheck::Valid(nonce)
        }
    }
}

/// The parts of a stamp text in its one exact shape.
fn parse(text: &str) -> Option<(i64, [u8; 16], [u8; 32])> {
    if text.len() > MAX_STAMP_BYTES {
        return None;
    }
    let mut parts = text.split('.');
    let (Some(VERSION), Some(time), Some(nonce), Some(mac), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    // Digits only, no sign and no leading zero: one text for each time.
    let canonical = !time.is_empty()
        && time.len() <= 11
        && time.bytes().all(|b| b.is_ascii_digit())
        && (time == "0" || !time.starts_with('0'));
    if !canonical {
        return None;
    }
    let issued_at = time.parse::<i64>().ok()?;
    Some((issued_at, hex::decode(nonce)?, hex::decode(mac)?))
}
