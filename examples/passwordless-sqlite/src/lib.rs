//! Async SQLx/SQLite reference for passwordless sign-in.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `passwordless_auth::sql`
//! on a real SQLite database the way a Worker runs them on D1: every
//! statement or batch is its own atomic unit, and there is no interactive
//! transaction around them. A redemption is three units: reserve one
//! attempt (a guarded `UPDATE … RETURNING`), compare the proof (pure), and
//! run the redeem batch (consume the challenge, insert exactly one session
//! with a unique authentication cause). Sessions are stored only as SHA-256
//! digests of their tokens. Bearer material is returned only after an
//! acknowledged commit. Every failure is the same [`RedeemOutcome::Refused`].
//!
//! Modules: `store` creates the schema, issues challenges with the send
//! limits and emulates a D1 batch; `redeem` runs a redemption; `bearer`
//! makes session secrets.

mod bearer;
mod redeem;
mod store;

pub use redeem::redeem_and_rotate;
pub use store::{
    ConfirmPage, IssueRequest, Issued, confirm_page, initialize, issue_challenge, run_batch,
};

/// A database failure whose raw engine text is intentionally not exposed by
/// this reusable boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The database failed or was unreachable.
    Unavailable,
    /// The operating-system random generator failed.
    Random,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "passwordless storage is unavailable",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for StorageError {}

/// A newly issued signed-in bearer. It deliberately has no `Debug`,
/// `Display`, `Clone`, or serialization implementation.
pub struct SessionBearer {
    pub(crate) token: String,
    pub(crate) csrf: String,
}

impl SessionBearer {
    /// The session token: 32 random bytes as 64 lowercase hexadecimal characters.
    /// The database keeps only its SHA-256 digest.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The CSRF state bound to the session, in the same form as the token.
    pub fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The result of one redemption. There is one refusal for every cause (no
/// attempt left, wrong browser, wrong proof, expired, lost race, storage
/// error, unknown commit), so the reply reveals nothing about the code.
/// After a refusal the user types the code again or asks for a new one.
pub enum RedeemOutcome {
    /// Refused; the browser keeps no new bearer.
    Refused,
    /// One fresh bearer became usable after commit.
    Authenticated(SessionBearer),
}

/// What the browser presented.
#[derive(Clone, Copy)]
pub enum Presented<'a> {
    /// The code typed in the browser that asked, with its pending cookie.
    Code {
        /// The pending-session token from the browser's cookie.
        pending_token: &'a str,
        /// The code as typed.
        code: &'a str,
    },
    /// The link, after the confirm page showed the address and the user
    /// pressed its button; any browser, but the one that opened that page.
    Link {
        /// The challenge id from the form.
        challenge_id: &'a str,
        /// The link token from the form.
        token: &'a str,
        /// The principal that the confirm page showed (see [`confirm_page`]).
        shown_principal: &'a str,
        /// The nonce from the `__Host-sign-in-confirm` cookie (`""`: none).
        cookie_nonce: &'a str,
        /// The nonce from the form.
        form_nonce: &'a str,
    },
}

/// Inputs to one redemption.
pub struct RedeemRequest<'a> {
    /// The application scope of the challenge and session.
    pub app: &'a str,
    /// The challenge purpose, for example `sign-in`.
    pub purpose: &'a str,
    /// The code or the link.
    pub presented: Presented<'a>,
    /// Host-selected lifetime of the new session; the challenge does not
    /// limit it, and the database clock starts it.
    pub session_lifetime: passwordless_auth::SessionLifetime,
}

#[cfg(test)]
mod tests;
