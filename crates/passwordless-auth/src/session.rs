//! Browser-session helpers: the stored form of a token, and the CSRF check.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// SHA-256 of a session token (a pending-session or a signed-in token, as
/// the browser presents it in its cookie): the only form that is stored.
pub fn session_digest(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// Compares the CSRF state of a session (as
/// [`crate::sql::SELECT_SIGNED_IN_SESSION`] returns it) with the value that
/// a form posted, in constant time. Values of different lengths never match.
pub fn csrf_matches(stored: &[u8], presented: &[u8]) -> bool {
    bool::from(stored.ct_eq(presented))
}
