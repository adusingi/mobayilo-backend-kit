//! Public forms with spam protection: contact and feedback forms whose
//! fields are checked by one definition, written as accessible HTML that
//! needs no JavaScript, and guarded by layers that need no account at
//! another service.
//!
//! The crate is pure: no I/O, no database and no clock. The app passes the
//! time, runs the SQL of [`sql`] with its own driver, sends the email with
//! `mail-delivery`, and counts the minute limits with `rate-limit`.
//!
//! The layers of one `POST`, in order:
//!
//! 1. [`check_request`]: the same origin, and the declared size.
//! 2. [`Form::receive`]: the size, a field that comes twice, the trap
//!    field, the signed stamp (signature, form, age), the fields with their
//!    link limits. The answer is [`Accepted`] or a typed [`Refusal`].
//! 3. Optional: Cloudflare Turnstile ([`turnstile`]).
//! 4. [`sql::record`]: one send per stamp and the daily limits, in one
//!    batch of two statements; [`sql::Record::decide`] gives the
//!    [`sql::SendDecision`].
//!
//! Values, stamps, keys and statements have no `Debug` that shows them:
//!
//! ```compile_fail,E0277
//! let keys = forms::FormKeys::new(&[7; 32]).unwrap();
//! println!("{:?}", keys);
//! ```
//!
//! ```compile_fail,E0277
//! const F: forms::Form = forms::Form::new("f", &[forms::Field::line("a", "A")]);
//! let keys = forms::FormKeys::new(&[7; 32]).unwrap();
//! let stamp = keys.stamp(&F, 1_766_000_000).unwrap();
//! println!("{:?}", stamp);
//! ```
//!
//! ```compile_fail,E0277
//! let statement = forms::sql::prune(1_766_000_000).unwrap();
//! println!("{:?}", statement.params()[0]);
//! ```
//!
//! Modules: `definition` and `form` hold the definition and its `const`
//! checks, `read` reads a body and checks each field, `entry` holds the
//! typed and checked values, `stamp` and `keys` the signed stamp and the
//! keyed digests, `origin` the checks before the body, `receive` the order
//! of the layers, `html` the HTML, [`turnstile`] the optional Turnstile
//! check, [`sql`] the storage contract.

mod definition;
mod entry;
mod form;
mod hex;
mod html;
mod keys;
mod origin;
mod read;
mod receive;
pub mod sql;
mod stamp;
pub mod turnstile;

pub use definition::{
    CHECKBOX_VALUE, Choice, DEFAULT_MAX_LINKS, DefinitionError, Field, Kind, MAX_CHOICES,
    MAX_FIELD_CHARS, MAX_FIELDS, MAX_FORM_NAME_BYTES, MAX_NAME_BYTES,
};
pub use entry::{Checked, Entry, Problem};
pub use form::Form;
pub use html::{Page, escape};
pub use keys::{FormKeys, MASTER_KEY_BYTES};
pub use origin::{RequestHeaders, check_request, request_is_same_origin};
pub use receive::{Accepted, Refusal};
pub use stamp::{
    DEFAULT_MAX_AGE_SECONDS, DEFAULT_MIN_AGE_SECONDS, MAX_AGE_LIMIT_SECONDS, MAX_STAMP_BYTES,
    Stamp, StampPolicy,
};

/// The name of the hidden field of the stamp.
pub const STAMP_FIELD: &str = "form_stamp";
/// The name of the trap field. It has no `autocomplete` meaning, so a
/// browser has no reason to fill it.
pub const TRAP_FIELD: &str = "extra_details";
/// The name of the field that the Turnstile widget adds.
pub const TURNSTILE_FIELD: &str = "cf-turnstile-response";

/// Every time that the host passes is Unix **seconds** below this value
/// (10^11, the year 5138). A value in milliseconds is above it and is
/// refused. On a Worker: `Math.floor(Date.now() / 1000)`.
pub const LATEST_UNIX_SECONDS: i64 = 100_000_000_000;

/// Errors of the crate. No variant carries a value, a key or a stamp, so
/// `Debug` and `Display` reveal none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The master key is not [`MASTER_KEY_BYTES`] bytes.
    InvalidKey,
    /// A time is negative or not below [`LATEST_UNIX_SECONDS`] (for example
    /// milliseconds).
    InvalidTime,
    /// A stamp policy or a daily limit is out of its range.
    InvalidPolicy,
    /// The operating-system random generator failed.
    Random,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidKey => "form master key is not 32 bytes",
            Self::InvalidTime => "form time is not unix seconds",
            Self::InvalidPolicy => "form policy or limit is out of range",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for Error {}

/// `Ok` when `now` is Unix seconds below [`LATEST_UNIX_SECONDS`].
pub(crate) fn check_time(now: i64) -> Result<(), Error> {
    if (0..LATEST_UNIX_SECONDS).contains(&now) {
        Ok(())
    } else {
        Err(Error::InvalidTime)
    }
}
