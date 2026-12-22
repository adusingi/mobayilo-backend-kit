//! The keys of the crate, derived from the app's 32-byte master key with
//! HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), and the keyed digests
//! that the table of the daily limits stores.

use crate::Error;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub(crate) type HmacSha256 = Hmac<Sha256>;

/// The length of the master key, in bytes.
pub const MASTER_KEY_BYTES: usize = 32;
/// HKDF salt. Frozen: a change makes every open stamp and every stored
/// digest unusable.
const KEY_SALT: &[u8] = b"forms.v1";
const STAMP_KEY_INFO: &[u8] = b"form-stamp";
const SEND_KEY_INFO: &[u8] = b"form-send-digest";
const SEND_DOMAIN: &[u8] = b"forms/send/v1\0";

/// The keys of the forms of one app, deliberately without `Debug`,
/// `Display` or serialization.
///
/// Derived from the app's 32-byte master key, for example the key that
/// also derives the sign-in keys of `passwordless-auth`: the salt and the
/// labels differ, so no derived key is equal to a key of another crate.
pub struct FormKeys {
    pub(crate) stamp: HmacSha256,
    send: HmacSha256,
}

impl FormKeys {
    /// Derives the stamp key and the digest key from `master`.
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
            stamp: derive(&hkdf, STAMP_KEY_INFO)?,
            send: derive(&hkdf, SEND_KEY_INFO)?,
        })
    }

    /// The keyed digest of `value` of `kind` for `form`. Each field is
    /// length-prefixed, so two different inputs never give the same bytes.
    pub(crate) fn digest(&self, form: &str, kind: &str, value: &[u8]) -> [u8; 32] {
        let mut mac = self.send.clone();
        mac.update(SEND_DOMAIN);
        for field in [form.as_bytes(), kind.as_bytes(), value] {
            mac.update(&(field.len() as u64).to_be_bytes());
            mac.update(field);
        }
        mac.finalize().into_bytes().into()
    }
}

fn derive(hkdf: &Hkdf<Sha256>, info: &[u8]) -> Result<HmacSha256, Error> {
    let mut okm = [0_u8; 32];
    hkdf.expand(info, &mut okm).map_err(|_| Error::InvalidKey)?;
    HmacSha256::new_from_slice(&okm).map_err(|_| Error::InvalidKey)
}
