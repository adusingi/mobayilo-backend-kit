//! The keys of the crate, derived from the app's 32-byte master key with
//! HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), the confirmation token,
//! its keyed digest, and the signature of an unsubscribe link.

use crate::Error;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// The length of the master key, in bytes.
pub const MASTER_KEY_BYTES: usize = 32;
/// The random bytes of a confirmation token: 256 bits.
pub(crate) const TOKEN_BYTES: usize = 32;
/// HKDF salt. Frozen: a change breaks every open confirmation link and
/// every unsubscribe link in old emails.
const KEY_SALT: &[u8] = b"newsletter.v1";
const CONFIRM_KEY_INFO: &[u8] = b"newsletter-confirm-digest";
const UNSUBSCRIBE_KEY_INFO: &[u8] = b"newsletter-unsubscribe-link";
const CONFIRM_DOMAIN: &[u8] = b"newsletter/confirm/v1\0";
const UNSUBSCRIBE_DOMAIN: &[u8] = b"newsletter/unsubscribe/v1\0";

/// The keys of the newsletter of one app, deliberately without `Debug`,
/// `Display` or serialization.
///
/// Derived from the app's 32-byte master key, for example the key that also
/// derives the keys of `passwordless-auth` and `forms`: the salt and the
/// labels differ, so no derived key is equal to a key of another crate.
pub struct NewsletterKeys {
    confirm: HmacSha256,
    unsubscribe: HmacSha256,
}

impl NewsletterKeys {
    /// Derives the confirmation key and the unsubscribe key from `master`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when `master` is not 32 bytes.
    pub fn new(master: &[u8]) -> Result<Self, Error> {
        if master.len() != MASTER_KEY_BYTES {
            return Err(Error::InvalidKey);
        }
        let hkdf = Hkdf::<Sha256>::new(Some(KEY_SALT), master);
        Ok(Self {
            confirm: derive(&hkdf, CONFIRM_KEY_INFO)?,
            unsubscribe: derive(&hkdf, UNSUBSCRIBE_KEY_INFO)?,
        })
    }

    /// The keyed digest of a confirmation token of `list`: the only form of
    /// the token that the table holds.
    pub(crate) fn confirm_digest(&self, list: &str, token: &[u8; TOKEN_BYTES]) -> [u8; 32] {
        let mut mac = self.confirm.clone();
        mac.update(CONFIRM_DOMAIN);
        prefixed(&mut mac, list.as_bytes());
        mac.update(token);
        mac.finalize().into_bytes().into()
    }

    /// The signature of subscriber `id` of `list` in an unsubscribe link.
    pub(crate) fn unsubscribe_mac(&self, list: &str, id: i64) -> [u8; 32] {
        let mut mac = self.unsubscribe.clone();
        mac.update(UNSUBSCRIBE_DOMAIN);
        prefixed(&mut mac, list.as_bytes());
        mac.update(&id.to_be_bytes());
        mac.finalize().into_bytes().into()
    }

    /// Whether `given` is the signature of `id` of `list`, compared in
    /// constant time with `subtle`.
    pub(crate) fn unsubscribe_matches(&self, list: &str, id: i64, given: &[u8; 32]) -> bool {
        bool::from(self.unsubscribe_mac(list, id).ct_eq(given))
    }
}

fn prefixed(mac: &mut HmacSha256, field: &[u8]) {
    mac.update(&(field.len() as u64).to_be_bytes());
    mac.update(field);
}

fn derive(hkdf: &Hkdf<Sha256>, info: &[u8]) -> Result<HmacSha256, Error> {
    let mut okm = [0_u8; 32];
    hkdf.expand(info, &mut okm).map_err(|_| Error::InvalidKey)?;
    HmacSha256::new_from_slice(&okm).map_err(|_| Error::InvalidKey)
}

/// A confirmation token: 256 random bits, written as 64 lowercase
/// hexadecimal characters in the link of the confirmation email. The table
/// holds only its keyed digest. Deliberately without `Debug` and `Clone`.
pub struct ConfirmToken {
    pub(crate) bytes: [u8; TOKEN_BYTES],
}

impl ConfirmToken {
    /// A new token from the operating-system random generator.
    pub(crate) fn generate() -> Result<Self, Error> {
        let mut bytes = [0_u8; TOKEN_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
        Ok(Self { bytes })
    }

    /// The token as 64 lowercase hexadecimal characters: the value of the
    /// field [`crate::TOKEN_FIELD`] of the link. Never log it.
    pub fn as_hex(&self) -> String {
        crate::link::hex(&self.bytes)
    }
}
