//! What every command line needs, one time.
//!
//! A product describes itself as plain data ([`App`]), adds its commands
//! ([`Entry`]) to a [`Program`] and calls [`Program::main`]. The program then
//! has:
//!
//! - data on standard output and all the rest on standard error, for people
//!   or as JSON with `--json` ([`Output`]);
//! - errors with a fixed code, a message and a hint ([`CliError`]), and one
//!   list of exit codes ([`Exit`]);
//! - text of other people as plain text ([`plain`]), and tables that never
//!   cut a link ([`Table`]);
//! - calls to one server with limits and no redirect ([`Session::call`]);
//! - a token in the keychain that is never shown and never goes to a server
//!   that only a flag named ([`Session::token`]);
//! - the commands `login`, `logout`, `status`, `doctor`, `commands` and
//!   `completion`.
//!
//! Everything that comes from the computer goes through [`Machine`], so a
//! test runs the whole program in its own process (feature `testkit`).
//!
//! This is a connection crate: it uses the terminal, HTTP and the keychain.
//! It is native only, and no logic crate depends on it.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod answer;
mod app;
mod builtin;
mod client;
mod credentials;
mod entry;
mod error;
mod help;
mod keychain;
mod machine;
mod output;
pub mod plain;
mod program;
mod server;
mod session;
mod shell;
mod table;
#[cfg(feature = "testkit")]
pub mod testkit;
mod token;
mod usage;

pub use app::App;
/// The argument types of an [`Entry`], so that a product uses the same version.
pub use clap;
pub use client::ApiCall;
pub use entry::Entry;
pub use error::{CliError, Exit};
pub use machine::Machine;
pub use output::{Layout, Output, View};
pub use program::{GLOBAL_FLAGS, Program};
pub use session::Session;
pub use shell::shell_word;
pub use table::Table;
pub use token::{Source, Token};
