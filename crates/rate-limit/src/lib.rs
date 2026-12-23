//! Rate limits per caller, with the counter outside the crate.
//!
//! The host gives the client address that it trusts, its [`Levels`], a
//! [`Counter`] (for example an adapter of the Cloudflare rate-limit
//! binding) and the result of its own token parser (for example
//! `TokenFormat::from_headers` of `api-tokens`); the crate never sees the
//! text of a token. [`admit`] runs the checks of one request in a fixed
//! order:
//!
//! 1. The client at the outer level. A refusal stops here, before any
//!    token lookup.
//! 2. No token: the client at the anonymous level.
//! 3. A malformed token: [`Denied::UnknownToken`], counted at the outer
//!    level only.
//! 4. A token: the host looks it up. Found: the token at the token level.
//!    Not found: [`Denied::UnknownToken`], never the anonymous level.
//!
//! A route with one limit and no token uses [`check_client`], and a limit
//! of a whole network uses [`check_network`], both with the same failure
//! rule.
//!
//! The crate is pure: no I/O and no dependency. A counter gives only
//! "within", "over" or "failed", so a [`Refusal`] carries the seconds for
//! `Retry-After` and no "remaining" number.
//!
//! [`NetworkKey`] is the network of a client (an IPv6 /48), for a limit
//! of a whole network.
//!
//! Modules: `key` makes the keys that a counter receives and the network key, `level` holds a
//! limit and what a counter failure means, `admit` is the order and the check of one level.

mod admit;
mod key;
mod level;

pub use admit::{Admitted, Count, Counter, Denied, Refusal, admit, check_client, check_network};
pub use key::{ClientKey, Key, MAX_ADDRESS_BYTES, NetworkKey, TokenKey};
pub use level::{Level, Levels, OnFailure, Period};
