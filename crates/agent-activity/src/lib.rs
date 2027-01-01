//! A record of what the agents of a person did, and when, so that the
//! person can read it later.
//!
//! An [`Action`] is one call of a tool by an active token. [`sql::insert`]
//! makes its statement, [`sql::list`] and [`sql::list_for_token`] read the
//! records of one principal in pages, and [`sql::prune`] removes old ones.
//! The crate is pure: no I/O and no dependency. The host runs the SQL.
//!
//! A record holds no argument and no text of the caller. The only free text
//! is the name of the token, which its owner chose, and the short target,
//! which the product gives.
//!
//! Two rules for a value that is wrong:
//!
//! - **Who and when** (app, principal, token id, time) is never changed. A
//!   wrong one is an [`Error`], because a changed one would be a record about
//!   another person. These values come from the host and from its token
//!   store, so a wrong one is a mistake in the program.
//! - **All other text** is never an error. Text that is too long is cut and
//!   ends with `…`, and a character that a page must not show becomes `�`.
//!   So a strange name or target never loses the record of a real change.
//!
//! Values have no `Debug`, because a principal can be an email address:
//!
//! ```compile_fail,E0277
//! fn show(action: &agent_activity::Action<'_>) { println!("{action:?}"); }
//! ```
//!
//! ```compile_fail,E0277
//! let list = agent_activity::sql::list("app", "person@example.com", None, 20).unwrap();
//! println!("{:?}", list.params()[1]);
//! ```
//!
//! ```compile_fail,E0277
//! let list = agent_activity::sql::list("app", "person@example.com", None, 20);
//! println!("{list:?}");
//! ```
//!
//! Modules: `action` is the record and its effect, `check` holds the two
//! rules above, [`sql`] is the storage contract.

mod action;
mod check;
pub mod sql;

pub use action::{Action, Effect};

/// The longest token name that is stored whole, in bytes of UTF-8. It is the
/// limit of `api-tokens`, so a name from there is not cut, except when
/// characters in it are replaced (`\u{fffd}` can have more bytes).
pub const MAX_NAME_BYTES: usize = 100;
/// The longest tool, interface or outcome that is stored whole, in bytes.
pub const MAX_WORD_BYTES: usize = 128;
/// The longest target that is stored whole, in bytes of UTF-8.
pub const MAX_TARGET_BYTES: usize = 500;
/// The largest id: 2^53 - 1, so a JavaScript number holds it exactly.
pub const MAX_ID: i64 = (1 << 53) - 1;
/// Every time that the host passes is Unix **seconds** below this value
/// (10^11, the year 5138). A value in milliseconds is above it and is
/// refused. On a Worker: `Math.floor(Date.now() / 1000)`.
pub const LATEST_UNIX_SECONDS: i64 = 100_000_000_000;

/// Errors of the crate. No variant carries a value, so `Debug` and `Display`
/// reveal none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// An app or a principal is not 1 to 255 bytes of visible ASCII, or a
    /// token id, a cursor or a number of rows is out of its range.
    InvalidInput,
    /// A time is negative or not below [`LATEST_UNIX_SECONDS`] (for example
    /// milliseconds).
    InvalidTime,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "agent activity input is invalid",
            Self::InvalidTime => "agent activity time is invalid",
        })
    }
}

impl std::error::Error for Error {}
