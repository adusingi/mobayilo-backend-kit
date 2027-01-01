//! The command line of a tool registry.
//!
//! [`add_tools`] adds one command for each tool of an
//! [`agent_surface::Registry`] to a [`cli_base::Program`]. A tool needs no
//! more information: `list_items` is the command `list-items`, each input
//! field is a flag, and the example is the example of the tool. A
//! [`ToolCommand`] gives a tool better words, positional fields, a table, a
//! next page and more.
//!
//! - The request is the one of [`agent_surface::rest::client_request`], so it
//!   is always the request that the REST interface reads.
//! - The token goes only to a tool with [`agent_surface::Access::Token`].
//! - A tool that changes something has `--dry-run`. A tool that can remove or
//!   overwrite data asks first, and has `--yes`.
//! - Nothing that the server sends becomes a flag or a second command in the
//!   command for the next page.
//! - A tool with a mistake in its [`ToolCommand`] gets no command, so the
//!   mistake cannot make a wrong request. `testkit::check` names the mistake.
//!
//! [`call`] and [`dry_run`] are for a command that a product writes by hand.
//!
//! This is a connection crate, as `cli-base`: it is native only, and no logic
//! crate depends on it.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod command;
mod field;
mod line;
mod mistakes;
mod names;
mod prepared;
mod request;
mod scan;
mod schema;
#[cfg(feature = "testkit")]
pub mod testkit;
mod value;
mod view;

use agent_surface::Registry;
use cli_base::Program;

pub use command::{Paging, ToolCommand, ViewFn};
pub use request::{call, dry_run};

/// Adds one command for each tool of `registry` to `program`, in the order
/// of the registry. `commands` says more about some of the tools.
///
/// A tool with a mistake in its [`ToolCommand`] gets no command. Run
/// `testkit::check` in a test: it names every mistake.
#[must_use]
pub fn add_tools<B: ?Sized + 'static>(
    program: Program,
    registry: &Registry<B>,
    commands: &[ToolCommand],
) -> Program {
    let all = prepared::prepare(program.app(), registry, commands);
    let mistakes = mistakes::find(program.app(), &all, commands);
    all.into_iter()
        .filter(|one| !mistakes.iter().any(|m| m.tool == one.tool.name))
        .fold(program, |program, one| program.command(one.entry()))
}
