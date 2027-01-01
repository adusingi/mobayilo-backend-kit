//! Async SQLx/SQLite reference host for API tokens.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `api_tokens::sql` on a
//! real SQLite database the way a Worker runs them on D1: every statement
//! or batch is its own atomic unit, and there is no interactive
//! transaction around them. A request with a token is two units: find the
//! token (one `SELECT`), then touch "last used" (one guarded `UPDATE`,
//! skipped inside the interval). Other requests run between the units.
//!
//! Modules: `store` binds statements and emulates a D1 batch; `tokens`
//! has one function per operation of the contract.

mod store;
mod tokens;

pub use store::{initialize, migrate_0_7, run_batch};
pub use tokens::{
    TokenInfo, authenticate, create_token, find, import, list_tokens, revoke, revoke_all,
    set_permissions, touch,
};

/// A failure of this reference host. No variant carries a token, a digest,
/// a principal or the text of the database engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostError {
    /// The crate refused the input (shape, header, scope, time).
    Refused(api_tokens::Error),
    /// The database failed or was unreachable.
    Unavailable,
}

impl From<api_tokens::Error> for HostError {
    fn from(error: api_tokens::Error) -> Self {
        Self::Refused(error)
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(error) => error.fmt(f),
            Self::Unavailable => f.write_str("api token storage is unavailable"),
        }
    }
}

impl std::error::Error for HostError {}

#[cfg(test)]
mod tests;
