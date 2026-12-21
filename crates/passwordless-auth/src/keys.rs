//! Key derivation and keyed proof digests.

use crate::{Error, ProofDigest};
use ring::hkdf;
use ring::hmac;
use subtle::ConstantTimeEq;

const MASTER_BYTES: usize = 32;
const KEY_SALT: &[u8] = b"mobayilo.passwordless-auth.v1";
const CODE_KEY_INFO: &[u8] = b"email-code-proof";
const LINK_KEY_INFO: &[u8] = b"email-link-proof";
const DIGEST_DOMAIN: &[u8] = b"passwordless-auth/challenge/v1\0";

/// App-owned keys, deliberately without `Debug`, `Display`, or serialization.
/// Different applications must configure different master keys.
pub struct ChallengeKeys {
    pub(crate) code: hmac::Key,
    pub(crate) link: hmac::Key,
}

impl ChallengeKeys {
    /// Derives independent code and link keys from one app-owned 256-bit key
    /// with HKDF-SHA256. A digest made with one key never verifies with the
    /// other, so a code cannot be presented as a link or the reverse.
    pub fn new(master: &[u8]) -> Result<Self, Error> {
        if master.len() != MASTER_BYTES {
            return Err(Error::InvalidKey);
        }
        let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, KEY_SALT).extract(master);
        Ok(Self {
            code: derive_hmac(&prk, CODE_KEY_INFO)?,
            link: derive_hmac(&prk, LINK_KEY_INFO)?,
        })
    }
}

fn derive_hmac(prk: &hkdf::Prk, info: &'static [u8]) -> Result<hmac::Key, Error> {
    let infos = [info];
    let okm = prk
        .expand(&infos, hmac::HMAC_SHA256)
        .map_err(|_| Error::InvalidKey)?;
    Ok(hmac::Key::from(okm))
}

/// Computes the keyed digest of `secret`, bound to the app, purpose,
/// principal and challenge id. Each field is length-prefixed, so two different
/// scopes never produce the same input.
pub(crate) fn proof_digest(
    key: &hmac::Key,
    app: &str,
    purpose: &str,
    principal: &str,
    identifier: &str,
    secret: &[u8],
) -> ProofDigest {
    let mut context = hmac::Context::with_key(key);
    context.update(DIGEST_DOMAIN);
    for value in [
        app.as_bytes(),
        purpose.as_bytes(),
        principal.as_bytes(),
        identifier.as_bytes(),
    ] {
        context.update(&(value.len() as u64).to_be_bytes());
        context.update(value);
    }
    context.update(secret);
    let mut digest = [0_u8; 32];
    digest.copy_from_slice(context.sign().as_ref());
    digest
}

/// Compares two digests in constant time.
pub(crate) fn digest_matches(stored: &ProofDigest, computed: &ProofDigest) -> bool {
    bool::from(stored.ct_eq(computed))
}
