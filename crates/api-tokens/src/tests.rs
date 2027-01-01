//! Tests of the public contract: shapes, headers, statements and secrecy.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod created;
mod format;
mod headers;
mod permissions;
mod secrecy;
mod sql;

use crate::{PresentedToken, TokenFormat};

/// The prefix of the tests: neutral, as every prefix of the kit.
const PREFIX: &str = "app_live_";

fn format() -> TokenFormat {
    TokenFormat::new(PREFIX).unwrap()
}

/// A fixed, well-formed token of [`format`].
fn token() -> String {
    format!("{PREFIX}{}", "Ab-_".repeat(8))
}

fn presented(text: &str) -> PresentedToken {
    format().parse(text).unwrap()
}
