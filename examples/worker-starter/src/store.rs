//! The rows of the statements of `passwordless_auth::sql`, which
//! `worker_host::d1` runs, and the check of their migration.

use passwordless_auth::ReservedRow;
use passwordless_auth::sql;
use serde::Deserialize;

/// The second D1 migration that `wrangler d1 migrations apply` runs, after
/// `0001_passwordless_auth.sql` (the schema of 0.2.0, never edited).
const MIGRATION: &str = include_str!("../migrations/0002_passwordless_auth_0_3.sql");

/// The build fails when the newest migration no longer ends with the
/// crate's migration to 0.3.0: a new crate version with a new schema needs
/// a new migration file (the test `migration.rs` of `passwordless-sqlite`
/// checks that the schema of 0.2.0 and this migration give `sql::SCHEMA`).
const MIGRATION_MATCHES_CRATE: () = assert!(ends_with(MIGRATION, sql::MIGRATION_0_3));
const _: () = MIGRATION_MATCHES_CRATE;

/// Whether `text` ends with `suffix`, at build time.
pub const fn ends_with(text: &str, suffix: &str) -> bool {
    let (text, suffix) = (text.as_bytes(), suffix.as_bytes());
    if suffix.len() > text.len() {
        return false;
    }
    let offset = text.len() - suffix.len();
    let mut index = 0;
    while index < suffix.len() {
        if text[offset + index] != suffix[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// Column `with_code` of the first issue statement.
#[derive(Deserialize)]
pub struct WithCode {
    /// 1: the email carries a code; 0: only the link.
    pub with_code: i64,
}

/// The row of a reservation statement (see [`ReservedRow`]). D1 returns a
/// BLOB as an array of numbers, which `Vec<u8>` reads.
#[derive(Deserialize)]
pub struct Reserved {
    identifier: String,
    principal: String,
    digest: Vec<u8>,
    expires_at: i64,
    attempts: i64,
    attempt_limit: i64,
    reservation: i64,
}

impl From<Reserved> for ReservedRow {
    fn from(row: Reserved) -> Self {
        ReservedRow {
            identifier: row.identifier,
            principal: row.principal,
            digest: row.digest,
            expires_at: row.expires_at,
            attempts: row.attempts,
            attempt_limit: row.attempt_limit,
            reservation: row.reservation,
        }
    }
}

/// `principal` and `expires_at`: the confirm page row and the redeem claim.
#[derive(Deserialize)]
pub struct PrincipalRow {
    /// The address that the challenge is for.
    pub principal: String,
    /// Unix seconds.
    pub expires_at: i64,
}

/// `id` and `expires_at` of a new signed-in session.
#[derive(Deserialize)]
pub struct NewSession {
    /// Unix seconds, from the clock of the database.
    pub expires_at: i64,
}

/// A signed-in session, from `SELECT_SIGNED_IN_SESSION`.
#[derive(Deserialize)]
pub struct SignedIn {
    /// The address of the signed-in user.
    pub principal: String,
    /// 32 bytes; compare a posted value with `csrf_matches`.
    pub csrf_state: Vec<u8>,
}
