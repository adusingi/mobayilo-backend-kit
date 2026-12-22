//! The base64url alphabet of RFC 4648, section 5, without padding.
//!
//! The secret is 24 bytes: 8 groups of 3 bytes, so 32 characters and no
//! padding. Every string of 32 characters of the alphabet decodes to
//! exactly one 24-byte value, so a shape check is also a canonical check.

/// The 64 characters of the alphabet, in the order of their values.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Whether `byte` is a character of the alphabet.
pub(crate) fn is_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

/// Encodes `bytes`, whose length is a multiple of 3, without padding.
pub(crate) fn encode(bytes: &[u8]) -> String {
    let (groups, rest) = bytes.as_chunks::<3>();
    debug_assert!(rest.is_empty(), "whole groups only");
    let mut text = String::with_capacity(groups.len() * 4);
    for [first, second, third] in groups {
        let value = u32::from(*first) << 16 | u32::from(*second) << 8 | u32::from(*third);
        for shift in [18, 12, 6, 0] {
            let index = usize::try_from((value >> shift) & 0x3f).unwrap_or(0);
            text.push(char::from(ALPHABET[index]));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_rfc_4648_test_vectors() {
        // RFC 4648, section 10 (whole groups; base64url uses the same values).
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
        // The two characters that differ from standard base64.
        assert_eq!(encode(&[0xfb, 0xff, 0xbf]), "-_-_");
    }

    #[test]
    fn the_alphabet_is_the_character_check() {
        for byte in 0..=u8::MAX {
            assert_eq!(is_char(byte), ALPHABET.contains(&byte), "{byte}");
        }
    }
}
