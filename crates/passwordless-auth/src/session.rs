//! Browser-session helpers: the stored form of a token, the CSRF check and
//! the lifetime of a signed-in session.

use crate::Error;
use sha2::{Digest, Sha256};
use std::time::Duration;
use subtle::ConstantTimeEq;

/// The longest signed-in session that the crate creates: 400 days, the
/// longest cookie lifetime that current browsers keep.
pub const MAX_SESSION_LIFETIME: Duration = Duration::from_secs(400 * 24 * 60 * 60);

/// The lifetime of a new signed-in session (a host setting), from 1 second
/// to [`MAX_SESSION_LIFETIME`], in whole seconds. The redeem batch adds it
/// to the clock of the database, so the host never computes an expiry and
/// a value in milliseconds cannot pass (review 10, finding L2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionLifetime {
    seconds: i64,
}

impl SessionLifetime {
    /// Validates `lifetime`. Below one second or above
    /// [`MAX_SESSION_LIFETIME`]: [`Error::InvalidPolicy`]. Sub-second parts
    /// are dropped.
    pub fn new(lifetime: Duration) -> Result<Self, Error> {
        let seconds = lifetime.as_secs();
        if seconds == 0 || seconds > MAX_SESSION_LIFETIME.as_secs() {
            return Err(Error::InvalidPolicy);
        }
        // At most 34 560 000: far inside `i64` and the 53-bit range of D1.
        Ok(Self {
            seconds: seconds as i64,
        })
    }

    /// The lifetime in seconds.
    pub fn seconds(self) -> i64 {
        self.seconds
    }
}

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
