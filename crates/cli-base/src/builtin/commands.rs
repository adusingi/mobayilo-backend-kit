//! `commands`: the whole program in one call, for an agent.

use std::any::TypeId;

use clap::{Arg, ArgAction, Command};
use serde_json::{Value, json};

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
        "With --json it is the whole program in one call: commands, arguments, types, defaults, \
         examples and exit codes.",
    )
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
            json!({
                "command": entry.words().join(" "),
                "about": entry.about(),
                "details": entry.details_text(),
                "arguments": args,
                "examples": entry.examples(),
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
    command
        .get_arguments()
        .filter(|arg| arg.is_global_set() == global && !arg.is_hide_set())
        .filter(|arg| !matches!(arg.get_id().as_str(), "help" | "version"))
        .map(argument)
        .collect()
}

fn argument(arg: &Arg) -> Value {
    let switch = !arg.get_action().takes_values();
    let many = arg.get_num_args().is_some_and(|n| n.max_values() > 1);
    let defaults: Vec<_> = arg
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy())
        .collect();
    let choices: Vec<_> = arg
        .get_possible_values()
        .iter()
        .filter(|v| !switch && !v.is_hide_set())
        .map(|v| v.get_name().to_owned())
        .collect();
    json!({
        "name": arg.get_long().map_or_else(|| arg.get_id().to_string(), |long| format!("--{long}")),
        "positional": arg.is_positional(),
        "type": if switch { "switch" } else { value_type(arg) },
        "required": arg.is_required_set(),
        "repeats": many || matches!(arg.get_action(), ArgAction::Append | ArgAction::Count),
        "default": if switch { None } else { defaults.first() },
        "choices": choices,
        "help": arg.get_help().map(ToString::to_string),
    })
}

/// `integer`, `number`, `boolean` or `string`.
fn value_type(arg: &Arg) -> &'static str {
    let id = arg.get_value_parser().type_id();
    let is_one_of = |types: &[TypeId]| types.iter().any(|t| id == *t);
    if is_one_of(&[
        TypeId::of::<i64>(),
        TypeId::of::<u64>(),
        TypeId::of::<i32>(),
        TypeId::of::<u32>(),
        TypeId::of::<u16>(),
        TypeId::of::<u8>(),
        TypeId::of::<usize>(),
    ]) {
        "integer"
    } else if is_one_of(&[TypeId::of::<f64>(), TypeId::of::<f32>()]) {
        "number"
    } else if is_one_of(&[TypeId::of::<bool>()]) {
        "boolean"
    } else {
        "string"
    }
}
