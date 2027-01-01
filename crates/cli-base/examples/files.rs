//! A small program with one command, as in the README:
//! `cargo run -p cli-base --example files -- list --help`.

// README: begin
use cli_base::clap::{Arg, value_parser};
use cli_base::{ApiCall, App, Entry, Program, Table, View};
use serde_json::json;

const APP: App = App {
    name: "files",
    version: env!("CARGO_PKG_VERSION"),
    about: "Keep files and give each one a link",
    server: "https://files.example.com",
    server_variable: "FILES_SERVER",
    token_variable: "FILES_TOKEN",
    token_prefix: "files_",
    token_page: "/settings/tokens",
    token_route: Some("/api/v1/token"),
    website: Some("https://files.example.com"),
    issues: None,
};

/// The whole program.
pub fn program() -> Program {
    Program::new(APP).command(list())
}

fn list() -> Entry {
    let limit = Arg::new("limit")
        .long("limit")
        .value_parser(value_parser!(u32))
        .default_value("20")
        .help("The number of files");
    Entry::new(
        "list",
        "List the files, the newest first",
        |session, args| {
            let limit = args.get_one::<u32>("limit").copied().unwrap_or(20);
            let call = ApiCall::get(format!("/api/v1/files?limit={limit}"));
            let files = session.call(&call, true)?;
            session.output().print(&files, |data, layout| {
                let mut table = Table::new(["ID", "TITLE", "LINK"]);
                for file in data["files"].as_array().into_iter().flatten() {
                    let cell = |name: &str| file[name].as_str().unwrap_or_default();
                    table = table.row([cell("id"), cell("title"), cell("link")]);
                }
                View::new(table.render(layout)).note(format!("Total: {}", data["total"]))
            })
        },
    )
    .reads()
    .needs_token(true)
    .output(json!({ "type": "object", "properties": {
        "files": { "type": "array" },
        "total": { "type": "integer" },
    } }))
    .arg(limit)
    .example("files list")
    .example("files list --limit 5 --json")
}

fn main() -> std::process::ExitCode {
    program().main()
}
// README: end
