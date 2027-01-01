//! How a command and its arguments are written, for an agent that reads
//! `commands --json`.

use std::any::TypeId;

use clap::{Arg, ArgAction, Command};

/// The arguments that the description shows: the own ones of `command`, or the
/// global ones.
pub(super) fn visible(command: &Command, global: bool) -> impl Iterator<Item = &Arg> {
    command
        .get_arguments()
        .filter(move |arg| arg.is_global_set() == global && !arg.is_hide_set())
        .filter(|arg| !matches!(arg.get_id().as_str(), "help" | "version"))
}

/// The whole command: `files write --title <string> [--pinned[=true|false]]`.
/// Brackets: it can be left out. `(a | b)`: one of them.
pub(super) fn command(command: &Command, words: &str) -> String {
    let mut text = words.to_owned();
    let mut done: Vec<String> = Vec::new();
    for arg in visible(command, false) {
        if done.contains(&name(arg)) {
            continue;
        }
        let instead = if arg.is_required_set() {
            instead(command, arg)
        } else {
            Vec::new()
        };
        let form = argument(arg);
        text.push_str(&match (arg.is_required_set(), &instead[..]) {
            (true, []) => format!(" {form}"),
            (true, others) => format!(" ({form} | {})", others.join(" | ")),
            (false, _) => format!(" [{form}]"),
        });
        done.extend(instead);
    }
    text
}

/// One argument: `--limit <integer>`, `--on[=true|false]`, `<id:integer>`.
pub(super) fn argument(arg: &Arg) -> String {
    let name = name(arg);
    let choices = choices(arg);
    let value = if choices.is_empty() {
        value_type(arg).to_owned()
    } else {
        choices.join("|")
    };
    if !arg.get_action().takes_values() {
        return name;
    }
    if arg.is_positional() {
        let more = if repeats(arg) { "..." } else { "" };
        return format!("<{name}:{value}>{more}");
    }
    let optional = arg.get_num_args().is_some_and(|n| n.min_values() == 0);
    let form = match (arg.is_require_equals_set(), optional) {
        (true, true) => format!("{name}[={value}]"),
        (true, false) => format!("{name}=<{value}>"),
        (false, true) => format!("{name} [{value}]"),
        (false, false) => format!("{name} <{value}>"),
    };
    if repeats(arg) {
        return format!("{form} [{form}]...");
    }
    form
}

/// `--title`, or the name of a positional argument.
pub(super) fn name(arg: &Arg) -> String {
    arg.get_long()
        .map_or_else(|| arg.get_id().to_string(), |long| format!("--{long}"))
}

/// The arguments that can stand in the place of `arg`, such as `--clear-tags`
/// for a required `--tags`.
pub(super) fn instead(command: &Command, arg: &Arg) -> Vec<String> {
    visible(command, false)
        .filter(|other| command.get_arg_conflicts_with(other).contains(&arg))
        .map(name)
        .collect()
}

/// The argument can be given more than one time, or with more values.
pub(super) fn repeats(arg: &Arg) -> bool {
    arg.get_num_args().is_some_and(|n| n.max_values() > 1)
        || matches!(arg.get_action(), ArgAction::Append | ArgAction::Count)
}

/// The fixed values.
pub(super) fn choices(arg: &Arg) -> Vec<String> {
    if !arg.get_action().takes_values() {
        return Vec::new();
    }
    arg.get_possible_values()
        .iter()
        .filter(|v| !v.is_hide_set())
        .map(|v| v.get_name().to_owned())
        .collect()
}

/// `switch` (no value), `integer`, `number`, `boolean`, `json` (the name of the
/// value in the help is `json`) or `string`.
pub(super) fn value_type(arg: &Arg) -> &'static str {
    if !arg.get_action().takes_values() {
        return "switch";
    }
    if arg.get_value_names().is_some_and(|names| names == ["json"]) {
        return "json";
    }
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
