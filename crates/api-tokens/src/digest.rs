//! The stored form of a token: the SHA-256 digest of its full text.

use crate::Error;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Bytes of a SHA-256 digest.
pub(crate) const DIGEST_BYTES: usize = 32;

/// The SHA-256 digest of the full text of `token`, prefix included.
pub(crate) fn of_text(token: &str) -> [u8; DIGEST_BYTES] {
    Sha256::digest(token.as_bytes()).into()
}

/// A token as a request presented it, after the shape check: only the
/// digest of its full text. It deliberately has no `Debug`, `Display` or
/// `Clone`. Make one with [`crate::TokenFormat::parse`] or
/// [`crate::TokenFormat::from_headers`].
pub struct PresentedToken {
    pub(crate) digest: [u8; DIGEST_BYTES],
}

impl PresentedToken {
    /// Whether `stored` (the `digest` column of the row that the lookup
    /// found) is this digest, compared in constant time with `subtle`. A
    /// stored value that is not 32 bytes never matches.
    pub(crate) fn matches(&self, stored: &[u8]) -> bool {
        stored.len() == DIGEST_BYTES && bool::from(self.digest.as_slice().ct_eq(stored))
    }
}

/// A digest that another system made with the same rule (SHA-256 of the
/// full token text), for [`crate::sql::import`]. It deliberately has no
/// `Debug`, `Display` or serialization.
pub struct TokenDigest {
    pub(crate) bytes: [u8; DIGEST_BYTES],
}

impl TokenDigest {
    /// Reads a digest stored as text: exactly 64 lower-case hexadecimal
    /// characters, the form of `sha256sum` and of most hosts. Any other
    /// text (upper case, white space, a prefix such as `0x`, another
    /// length) is [`Error::InvalidDigest`]; the error never holds the text.
    pub fn from_hex(text: &str) -> Result<Self, Error> {
        let text = text.as_bytes();
        if text.len() != DIGEST_BYTES * 2 {
            return Err(Error::InvalidDigest);
        }
        let mut bytes = [0_u8; DIGEST_BYTES];
        for (byte, [high, low]) in bytes.iter_mut().zip(text.as_chunks::<2>().0) {
            *byte = nibble(*high)? << 4 | nibble(*low)?;
        }
        Ok(Self { bytes })
    }
}

/// The value of one lower-case hexadecimal character.
fn nibble(character: u8) -> Result<u8, Error> {
    match character {
        b'0'..=b'9' => Ok(character - b'0'),
        b'a'..=b'f' => Ok(character - b'a' + 10),
        _ => Err(Error::InvalidDigest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SHA-256 of `abc` (FIPS 180-2, appendix B.1).
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn hex_text_reads_to_the_same_bytes_as_the_hash() {
        let digest = TokenDigest::from_hex(ABC).unwrap_or_else(|_| panic!("valid hex"));
        assert_eq!(digest.bytes, of_text("abc"));
    }

    #[test]
    fn hex_text_of_any_other_shape_is_refused() {
        let upper = ABC.to_uppercase();
        let short = &ABC[..63];
        let long = format!("{ABC}0");
        let spaced = format!(" {}", &ABC[1..]);
        let prefixed = format!("0x{}", &ABC[2..]);
        let not_hex = format!("{}g", &ABC[..63]);
        let multibyte = format!("{}\u{e9}", &ABC[..62]);
        for bad in [
            upper.as_str(),
            short,
            &long,
            &spaced,
            &prefixed,
            &not_hex,
            &multibyte,
            "",
        ] {
            assert!(
                matches!(TokenDigest::from_hex(bad), Err(Error::InvalidDigest)),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_presented_digest_matches_only_its_own_32_bytes() {
        let presented = PresentedToken {
            digest: of_text("abc"),
        };
        assert!(presented.matches(&of_text("abc")));
        assert!(!presented.matches(&of_text("abd")));
        assert!(!presented.matches(&of_text("abc")[..31]));
        assert!(!presented.matches(&[]));
        let mut longer = of_text("abc").to_vec();
        longer.push(0);
        assert!(!presented.matches(&longer));
    }
}
