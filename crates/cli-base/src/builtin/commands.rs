//! `commands`: the whole program in one call, for an agent.

use clap::{Arg, Command};
use serde_json::{Value, json};

use super::form;
use crate::app::App;
use crate::entry::{Action, Entry};
use crate::error::{CliError, Exit};
use crate::output::Output;
use crate::program::Program;

/// The command `commands`.
pub(super) fn entry(app: &App) -> Entry {
    Entry::with_action(
        "commands",
        "List all commands, with --json also their arguments".to_owned(),
        Action::Describe,
    )
    .details(
        "With --json it is the whole program in one call. Each command has its form, its \
         arguments with types and defaults, its examples, the JSON Schema of its output, and if it \
         changes something, can remove something and needs a token.",
    )
    .reads()
    .needs_token(false)
    .output(json!({ "type": "object", "properties": {
        "name": { "type": "string" },
        "version": { "type": "string" },
        "about": { "type": "string" },
        "server": { "type": "string" },
        "variables": { "type": "object" },
        "global_arguments": { "type": "array" },
        "commands": { "type": "array" },
        "exit_codes": { "type": "array" },
    } }))
    .example(format!("{} commands", app.name))
    .example(format!("{} commands --json", app.name))
}

/// Prints the description of `program`.
pub(crate) fn describe(program: &Program, output: &Output) -> Result<(), CliError> {
    let app = program.app();
    let mut root = program.clap();
    root.build();
    let commands: Vec<Value> = program
        .entries()
        .map(|entry| {
            let command = entry
                .words()
                .iter()
                .try_fold(&root, |command, word| command.find_subcommand(word));
            let args = command.map(|c| arguments(c, false)).unwrap_or_default();
            let words = entry.words().join(" ");
            let form = command.map(|c| form::command(c, &format!("{} {words}", app.name)));
            let facts = entry.facts();
            json!({
                "command": words,
                "about": entry.about(),
                "details": entry.details_text(),
                "changes": facts.changes,
                "removes": facts.removes,
                "needs_token": facts.needs_token,
                "form": form,
                "arguments": args,
                "examples": entry.examples(),
                "output": facts.output,
            })
        })
        .collect();
    let exits: Vec<Value> = Exit::ALL
        .iter()
        .map(|exit| json!({ "code": exit.code(), "meaning": exit.meaning() }))
        .collect();
    let data = json!({
        "name": app.name,
        "version": app.version,
        "about": app.about,
        "server": app.server,
        "variables": { "server": app.server_variable, "token": app.token_variable },
        "global_arguments": arguments(&root, true),
        "commands": commands,
        "exit_codes": exits,
    });
    let names = program.entries().map(|e| e.words().join(" "));
    let width = names.clone().map(|n| n.len()).max().unwrap_or(0);
    let lines: Vec<String> = names
        .zip(program.entries())
        .map(|(name, entry)| format!("{} {name:<width$}  {}", app.name, entry.about()))
        .collect();
    output.value(&data, &lines.join("\n"))
}

/// The arguments of `command`: its own ones, or the global ones.
fn arguments(command: &Command, global: bool) -> Vec<Value> {
    let all = form::visible(command, global);
    all.map(|arg| argument(command, arg)).collect()
}

fn argument(command: &Command, arg: &Arg) -> Value {
    let switch = !arg.get_action().takes_values();
    let defaults: Vec<_> = arg
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy())
        .collect();
    json!({
        "name": form::name(arg),
        "form": form::argument(arg),
        "positional": arg.is_positional(),
        "type": form::value_type(arg),
        "required": arg.is_required_set(),
        "instead": form::instead(command, arg),
        "repeats": form::repeats(arg),
        "default": if switch { None } else { defaults.first() },
        "choices": form::choices(arg),
        "help": arg.get_help().map(ToString::to_string),
    })
}
