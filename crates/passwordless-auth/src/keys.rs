//! Key derivation and keyed digests (RustCrypto `hkdf`, `hmac`, `sha2`).

use crate::{Error, ProofDigest};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

const MASTER_BYTES: usize = 32;
/// HKDF salt. Frozen from the first release tag: a change makes every stored
/// digest unusable.
const KEY_SALT: &[u8] = b"passwordless-auth.v1";
const CODE_KEY_INFO: &[u8] = b"email-code-proof";
const LINK_KEY_INFO: &[u8] = b"email-link-proof";
const LIMIT_KEY_INFO: &[u8] = b"send-limit-subject";
const DIGEST_DOMAIN: &[u8] = b"passwordless-auth/challenge/v1\0";
const LIMIT_DOMAIN: &[u8] = b"passwordless-auth/send-limit/v1\0";

/// App-owned keys, deliberately without `Debug`, `Display`, or serialization.
/// Different applications must configure different master keys.
pub struct ChallengeKeys {
    pub(crate) code: HmacSha256,
    pub(crate) link: HmacSha256,
    limit: HmacSha256,
}

impl ChallengeKeys {
    /// Derives independent code, link and send-limit keys from one app-owned
    /// 256-bit key with HKDF-SHA256. A digest made with one key never
    /// verifies with another, so a code cannot be presented as a link or the
    /// reverse.
    pub fn new(master: &[u8]) -> Result<Self, Error> {
        if master.len() != MASTER_BYTES {
            return Err(Error::InvalidKey);
        }
        let hkdf = Hkdf::<Sha256>::new(Some(KEY_SALT), master);
        Ok(Self {
            code: derive_hmac(&hkdf, CODE_KEY_INFO)?,
            link: derive_hmac(&hkdf, LINK_KEY_INFO)?,
            limit: derive_hmac(&hkdf, LIMIT_KEY_INFO)?,
        })
    }

    /// The keyed digest that the send log stores instead of an email address
    /// or a client identifier (see [`crate::sql::RECORD_SEND`]).
    ///
    /// `kind` separates the namespaces (for example `address` and `client`).
    /// The host normalizes `value` first (for example a lowercased address,
    /// or an IPv6 /64 prefix), because different bytes are different
    /// subjects.
    pub fn limit_subject(&self, app: &str, kind: &str, value: &str) -> ProofDigest {
        let mut mac = self.limit.clone();
        mac.update(LIMIT_DOMAIN);
        for field in [app.as_bytes(), kind.as_bytes(), value.as_bytes()] {
            mac.update(&(field.len() as u64).to_be_bytes());
            mac.update(field);
        }
        mac.finalize().into_bytes().into()
    }
}

fn derive_hmac(hkdf: &Hkdf<Sha256>, info: &[u8]) -> Result<HmacSha256, Error> {
    let mut okm = [0_u8; 32];
    hkdf.expand(info, &mut okm).map_err(|_| Error::InvalidKey)?;
    HmacSha256::new_from_slice(&okm).map_err(|_| Error::InvalidKey)
}

/// Computes the keyed digest of `secret`, bound to the app, purpose,
/// principal and challenge id. Each field is length-prefixed, so two different
/// scopes never produce the same input.
pub(crate) fn proof_digest(
    key: &HmacSha256,
    app: &str,
    purpose: &str,
    principal: &str,
    identifier: &str,
    secret: &[u8],
) -> ProofDigest {
    let mut mac = key.clone();
    mac.update(DIGEST_DOMAIN);
    for value in [
        app.as_bytes(),
        purpose.as_bytes(),
        principal.as_bytes(),
        identifier.as_bytes(),
    ] {
        mac.update(&(value.len() as u64).to_be_bytes());
        mac.update(value);
    }
    mac.update(secret);
    mac.finalize().into_bytes().into()
}

/// Compares two digests in constant time.
pub(crate) fn digest_matches(stored: &ProofDigest, computed: &ProofDigest) -> bool {
    bool::from(stored.ct_eq(computed))
}
