//! Mistakes in the data of the product, and tools that a command line cannot
//! call completely. [`add_tools`](crate::add_tools) makes no command for such
//! a tool, and `testkit::check` names it and the reason.

use std::collections::BTreeSet;

use cli_base::{App, GLOBAL_FLAGS, Program};
use serde_json::Value;

use crate::command::{Paging, ToolCommand};
use crate::field::Field;
use crate::prepared::{Prepared, placeholder};
use crate::schema::Kind;

/// Names of arguments that a tool cannot have, besides the global flags.
const OWN_FLAGS: [&str; 4] = ["help", "version", "dry-run", "yes"];

/// One mistake.
pub(crate) struct Mistake {
    /// The name of the tool.
    pub tool: &'static str,
    /// What is wrong, in plain words.
    pub what: String,
}

/// Every mistake that needs no look at the answer of a tool.
pub(crate) fn find<B: ?Sized>(
    app: &App,
    all: &[Prepared<B>],
    commands: &[ToolCommand],
) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    for (i, command) in commands.iter().enumerate() {
        let mut add = |what: &str| {
            mistakes.push(Mistake {
                tool: command.tool,
                what: what.to_owned(),
            });
        };
        if !all.iter().any(|one| one.tool.name == command.tool) {
            add("there is no tool with this name");
        }
        if commands[..i].iter().any(|c| c.tool == command.tool) {
            add("it has two ToolCommands");
        }
    }
    let built_in = Program::new(*app);
    let built_in: Vec<&str> = built_in
        .entries()
        .flat_map(|entry| entry.words().iter().map(String::as_str))
        .collect();
    for (i, one) in all.iter().enumerate() {
        let mut whats = Vec::new();
        words(one, &built_in, &mut whats);
        for other in all.iter().enumerate().filter(|(j, _)| *j != i) {
            let (mine, other) = (format!("{} ", one.words), format!("{} ", other.1.words));
            if mine.starts_with(&other) || other.starts_with(&mine) {
                whats.push(format!(
                    "its words clash with the command `{}`",
                    other.trim()
                ));
            }
        }
        fields(one, &mut whats);
        whats.extend(missing(one));
        arguments(&one.fields, &mut whats);
        let tool = one.tool.name;
        mistakes.extend(whats.into_iter().map(|what| Mistake { tool, what }));
    }
    mistakes
}

fn words<B: ?Sized>(one: &Prepared<B>, built_in: &[&str], whats: &mut Vec<String>) {
    let words: Vec<&str> = one.words.split(' ').collect();
    if let Some(word) = words.iter().find(|word| !is_word(word)) {
        whats.push(format!("`{word}` is not a word of a command"));
    }
    if words.contains(&"help") || built_in.contains(&words[0]) {
        whats.push(format!("`{}` is a command of every program", one.words));
    }
}

/// Lowercase letters, digits and dashes, and no dash at the start.
fn is_word(word: &str) -> bool {
    let good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    !word.is_empty() && !word.starts_with('-') && word.chars().all(good)
}

/// What a command line cannot give to the tool. A command for only a part of
/// the input would look complete in the help.
fn missing<B: ?Sized>(one: &Prepared<B>) -> Vec<String> {
    let schema = one.tool.input_schema();
    let schema = schema.as_value();
    let mut whats = Vec::new();
    for word in ["oneOf", "anyOf", "allOf"] {
        if !schema[word].is_null() {
            whats.push(format!("the input is one of several forms ({word})"));
        }
    }
    let more = &schema["additionalProperties"];
    if !more.is_null() && more != false {
        whats.push("it takes fields with any name".to_owned());
    }
    let example = one.tool.example_input();
    let keys = |object: &Value| {
        let object = object.as_object().into_iter().flatten();
        object.map(|(name, _)| name.clone()).collect::<Vec<_>>()
    };
    let required = schema["required"].as_array().into_iter().flatten();
    let required = required.filter_map(Value::as_str).map(str::to_owned);
    let names = keys(&schema["properties"]).into_iter().chain(required);
    let names: BTreeSet<String> = names.chain(keys(&example)).collect();
    for name in names {
        if !one.fields.iter().any(|f| f.keys.contains(&name)) {
            whats.push(format!("no flag gives the field `{name}`"));
        }
    }
    let start = "a command cannot give every input";
    whats
        .iter()
        .map(|what| format!("{start}: {what}"))
        .collect()
}

/// Each field that the product names exists and can do what it says.
fn fields<B: ?Sized>(one: &Prepared<B>, whats: &mut Vec<String>) {
    let command = &one.command;
    let field = |name: &str| one.fields.iter().find(|f| f.name == name);
    let mut asked: Vec<&str> = Vec::new();
    let mut rest = command.question.unwrap_or_default();
    while let Some((_, name, after)) = placeholder(rest) {
        asked.push(name);
        rest = after;
    }
    let renamed = command.rename.iter().map(|(name, _)| *name);
    let named = command.positional.iter().chain(command.clear).copied();
    let paged = command.paging.map(Paging::input);
    for name in named.chain(renamed).chain(paged).chain(asked) {
        if field(name).is_none() {
            whats.push(format!("it has no input field `{name}`"));
        }
    }
    for field in command.clear.iter().filter_map(|name| field(name)) {
        if !field.nullable && !matches!(field.kind, Kind::List(_)) {
            let name = &field.name;
            whats.push(format!(
                "the field `{name}` cannot be null, so it cannot be cleared"
            ));
        }
    }
    let Some((paging, field)) = command.paging.and_then(|p| Some((p, field(p.input())?))) else {
        return;
    };
    let good = match paging {
        Paging::Next { .. } => matches!(field.kind, Kind::Text | Kind::Count | Kind::Integer),
        Paging::Offset { .. } => field.kind == Kind::Count,
    };
    let in_path = one
        .tool
        .rest
        .path_params
        .iter()
        .any(|p| p.name == field.name);
    if !good || in_path {
        whats.push(format!("the field `{}` cannot ask for a page", field.name));
    }
}

/// The arguments are different from each other, and a shell line can give
/// each positional one.
fn arguments(fields: &[Field], whats: &mut Vec<String>) {
    let flags: Vec<String> = fields.iter().flat_map(Field::flags).collect();
    for (i, flag) in flags.iter().enumerate() {
        if !is_word(flag) {
            whats.push(format!("`{flag}` is not a name of an argument"));
        }
        if GLOBAL_FLAGS.contains(&flag.as_str()) || OWN_FLAGS.contains(&flag.as_str()) {
            whats.push(format!(
                "--{flag} is a flag of every command: rename the field"
            ));
        }
        if flags[..i].contains(flag) {
            whats.push(format!("two fields have the name `{flag}`"));
        }
    }
    let mut positional: Vec<&Field> = fields.iter().filter(|f| f.index.is_some()).collect();
    positional.sort_by_key(|field| field.index);
    positional.pop();
    for field in positional {
        if !field.required || field.clear || matches!(field.kind, Kind::List(_)) {
            whats.push(format!(
                "the positional field `{}` must be the last one: it can have no value, or many",
                field.name
            ));
        }
    }
}
