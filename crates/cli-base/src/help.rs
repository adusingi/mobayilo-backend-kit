//! The text after the list of commands in the help of the program.

use crate::error::Exit;
use crate::program::Program;

/// How many examples the short help shows.
const EXAMPLES: usize = 5;

/// After the short help (`-h`, or the name of the program alone).
pub(crate) fn short(program: &Program) -> String {
    let name = program.app().name;
    let examples: Vec<&str> = program
        .entries()
        .filter_map(|entry| entry.examples().first())
        .take(EXAMPLES)
        .map(String::as_str)
        .collect();
    format!(
        "Examples:\n  {}\n\nMore: {name} --help, {name} <command> --help",
        examples.join("\n  ")
    )
}

/// After the long help (`--help`): also the variables, the exit codes and
/// where to find more.
pub(crate) fn long(program: &Program) -> String {
    let app = program.app();
    let name = app.name;
    let mut text = short(program);
    text.push_str(&format!(
        "\n\nToken:\n  Make one at {}{}, then run: {name} login\n  \
         On a machine with no keychain, set {}. It goes only to the default\n  \
         server and to the server in {}.",
        app.server.trim_end_matches('/'),
        app.token_page,
        app.token_variable,
        app.server_variable
    ));
    text.push_str("\n\nExit codes:");
    for exit in Exit::ALL {
        text.push_str(&format!("\n  {}  {}", exit.code(), exit.meaning()));
    }
    text.push_str(&format!("\n\nFor agents: {name} commands --json"));
    if let Some(website) = app.website {
        text.push_str(&format!("\nWeb page: {website}"));
    }
    if let Some(issues) = app.issues {
        text.push_str(&format!("\nReport a problem: {issues}"));
    }
    text
}
