//! A command line for a small catalog: `cargo run -p agent-cli --example
//! catalog -- --help`. The registry is the neutral one of the tests of
//! `agent-surface`; a product has its own.
#![allow(clippy::unwrap_used, missing_docs)]

#[path = "../../agent-surface/tests/common/mod.rs"]
mod surface;
pub use surface::REGISTRY;

// README: begin
use agent_cli::{ToolCommand, add_tools};
use cli_base::{App, Program};

const APP: App = App {
    name: "catalog",
    version: env!("CARGO_PKG_VERSION"),
    about: "Read and change the catalog",
    server: "https://catalog.example.com",
    server_variable: "CATALOG_SERVER",
    token_variable: "CATALOG_TOKEN",
    token_prefix: "cat_",
    token_page: "/settings/tokens",
    token_route: None,
    website: None,
    issues: None,
};

/// More about some of the tools. The others need nothing.
pub const COMMANDS: &[ToolCommand] = &[
    ToolCommand::new("list_items")
        .words("items list")
        .columns(&["id", "title", "tags"])
        .examples(&[
            "catalog items list",
            "catalog items list --tag tools --json",
        ]),
    ToolCommand::new("get_item")
        .words("items get")
        .positional(&["id"])
        .rename(&[("id", "id-or-slug")]),
];

/// The whole program: one command for each tool of the registry.
pub fn program() -> Program {
    let program = Program::new(APP).group("items", "Read the items");
    add_tools(program, &REGISTRY, COMMANDS)
}

fn main() -> std::process::ExitCode {
    program().main()
}
// README: end
