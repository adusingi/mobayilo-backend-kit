//! `completion`: the script that lets a shell complete the commands.

use clap::{Arg, ArgMatches, value_parser};
use clap_complete::Shell;
use serde_json::json;

use crate::app::App;
use crate::entry::{Action, Entry};
use crate::error::CliError;
use crate::output::Output;
use crate::program::Program;

/// The command `completion`.
pub(super) fn entry(app: &App) -> Entry {
    let name = app.name;
    Entry::with_action(
        "completion",
        "Print the completion script for a shell".to_owned(),
        Action::Complete,
    )
    .arg(
        Arg::new("shell")
            .required(true)
            .value_parser(value_parser!(Shell))
            .help("The shell"),
    )
    .reads()
    .needs_token(false)
    .output(json!({ "type": "object", "properties": {
        "shell": { "type": "string" },
        "script": { "type": "string" },
    } }))
    .example(format!("{name} completion zsh > _{name}"))
}

/// Prints the script for the shell in `matches`.
pub(crate) fn print(
    program: &Program,
    matches: &ArgMatches,
    output: &Output,
) -> Result<(), CliError> {
    let Some(shell) = matches.get_one::<Shell>("shell") else {
        return Err(CliError::usage("Missing: <shell>"));
    };
    let mut script = Vec::new();
    clap_complete::generate(*shell, &mut program.clap(), program.app().name, &mut script);
    let script = String::from_utf8_lossy(&script);
    if output.is_json() {
        let data = json!({ "shell": shell.to_string(), "script": script });
        return output.value(&data, "");
    }
    output.own_text(&script)
}
