//! A check of all commands of a program.

use std::collections::BTreeSet;

use clap::{Arg, Command};

use crate::entry::Facts;
use crate::program::{GLOBAL_FLAGS, Program};

/// Words that name a secret at the end of the name of an argument.
const SECRET: [&str; 7] = [
    "token",
    "secret",
    "password",
    "passwd",
    "passphrase",
    "credential",
    "credentials",
];

/// Checks `program`; every problem found, in plain words, or `Ok`.
///
/// - The data of the program is complete: a token prefix, and paths that
///   start with `/`.
/// - Each command has words that no other command has, and that are not the
///   start of the words of another command; each group has its line.
/// - Each command has a line of help and an example, and each example parses
///   as its own command.
/// - Each command says if it changes or removes something, if it needs a
///   token, and what its JSON output is.
/// - No argument takes a secret, and none has the name of a flag that every
///   command has.
///
/// # Errors
/// The list of problems, one on each line.
pub fn check(program: &Program) -> Result<(), String> {
    let mut problems = Vec::new();
    data(program, &mut problems);
    let names = names(program, &mut problems);
    if problems.is_empty() {
        // `clap` looks at its own rules only in a debug build, and stops the
        // program there; the checks above come first, with a better text.
        program.clap().debug_assert();
    }
    for (entry, name) in program.entries().zip(&names) {
        if entry.about().is_empty() {
            problems.push(format!("{name}: no line of help"));
        }
        if entry.examples().is_empty() {
            problems.push(format!("{name}: no example"));
        }
        facts(entry.facts(), name, &mut problems);
        for arg in entry.clap().get_arguments() {
            argument(name, arg, &mut problems);
        }
    }
    if problems.is_empty() {
        let root = program.clap();
        for (entry, name) in program.entries().zip(&names) {
            for example in entry.examples() {
                if let Err(problem) = parses(&root, program.app().name, name, example) {
                    problems.push(format!("{name}: the example `{example}` {problem}"));
                }
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// `commands --json` has no empty place.
fn facts(facts: &Facts, name: &str, problems: &mut Vec<String>) {
    if facts.changes.is_none() {
        problems.push(format!(
            "{name}: it does not say if it changes data: reads, changes or removes"
        ));
    }
    if facts.needs_token.is_none() {
        problems.push(format!(
            "{name}: it does not say if it needs a token: needs_token"
        ));
    }
    if facts.output.is_none() {
        problems.push(format!("{name}: it does not say what it prints: output"));
    }
}

fn data(program: &Program, problems: &mut Vec<String>) {
    let app = program.app();
    if app.token_prefix.is_empty() {
        problems.push("App::token_prefix is empty: a token in an error cannot be hidden".into());
    }
    for (name, path) in [
        ("token_page", Some(app.token_page)),
        ("token_route", app.token_route),
    ] {
        if path.is_some_and(|path| !path.starts_with('/')) {
            problems.push(format!("App::{name} does not start with /"));
        }
    }
    if let Err(e) = crate::server::Server::choose(app, None, None) {
        problems.push(format!("App::server: {}", e.message));
    }
}

/// The names of the commands, with the problems of names and groups.
fn names(program: &Program, problems: &mut Vec<String>) -> Vec<String> {
    let names: Vec<String> = program.entries().map(|e| e.words().join(" ")).collect();
    let mut seen = BTreeSet::new();
    for name in &names {
        if name.is_empty() {
            problems.push("a command has no words".to_owned());
        } else if !seen.insert(name) {
            problems.push(format!("{name}: two commands have these words"));
        }
        if names.iter().any(|n| n.starts_with(&format!("{name} "))) {
            problems.push(format!("{name}: it is a command and also a group"));
        }
    }
    groups(&program.clap(), "", problems);
    names
}

/// Each group needs a line of help.
fn groups(command: &Command, path: &str, problems: &mut Vec<String>) {
    for inside in command.get_subcommands().filter(|c| c.has_subcommands()) {
        let path = format!("{path}{}", inside.get_name());
        if inside.get_about().is_none_or(|a| a.to_string().is_empty()) {
            problems.push(format!("{path}: the group has no line of help"));
        }
        groups(inside, &format!("{path} "), problems);
    }
}

fn argument(name: &str, arg: &Arg, problems: &mut Vec<String>) {
    let id = arg.get_id().as_str();
    for name_of_arg in [Some(id), arg.get_long()].into_iter().flatten() {
        if GLOBAL_FLAGS.contains(&name_of_arg) {
            problems.push(format!("{name}: {name_of_arg} is a flag of every command"));
            return;
        }
        let lower = name_of_arg.to_lowercase().replace('_', "-");
        let last = lower.rsplit('-').next().unwrap_or_default();
        let secret = SECRET.contains(&last) || lower.ends_with("api-key") || last == "apikey";
        if secret && arg.get_action().takes_values() {
            problems.push(format!(
                "{name}: {name_of_arg} takes a secret. Read it from the standard input"
            ));
            return;
        }
    }
}

fn parses(root: &Command, app: &str, name: &str, example: &str) -> Result<(), String> {
    let args = example_args(app, example)
        .ok_or_else(|| format!("does not have the program {app}, or a quote is open"))?;
    let matches = root
        .clone()
        .try_get_matches_from(args)
        .map_err(|e| format!("does not parse: {}", e.to_string().trim_end()))?;
    let mut words = Vec::new();
    let mut matches = &matches;
    while let Some((word, inside)) = matches.subcommand() {
        words.push(word);
        matches = inside;
    }
    if words.join(" ") == name {
        Ok(())
    } else {
        Err(format!("is the command {}", words.join(" ")))
    }
}

/// The arguments of the program `app` in a line for a shell: `cat a.txt |
/// files upload -` gives `files`, `upload`, `-`. It knows quotes, pipes and
/// redirects, and no variables. `None`: the program is not in the line, or a
/// quote has no end.
#[must_use]
pub fn example_args(app: &str, example: &str) -> Option<Vec<String>> {
    let mut commands: Vec<Vec<String>> = vec![Vec::new()];
    let mut word: Option<String> = None;
    let mut chars = example.chars();
    let mut in_redirect = false;
    loop {
        let c = chars.next();
        match c {
            Some(quote @ ('\'' | '"')) => {
                let text = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        c if c == quote => break,
                        '\\' if quote == '"' => text.push(chars.next()?),
                        c => text.push(c),
                    }
                }
            }
            Some('\\') => word.get_or_insert_default().push(chars.next()?),
            None | Some('|' | '&' | ';' | '<' | '>' | ' ') => {
                // The word after `<` or `>` is the name of a file.
                if let Some(word) = word.take()
                    && !std::mem::take(&mut in_redirect)
                {
                    commands.last_mut()?.push(word);
                }
                match c {
                    None => break,
                    Some('|' | '&' | ';') => commands.push(Vec::new()),
                    Some('<' | '>') => in_redirect = true,
                    _ => {}
                }
            }
            Some(c) => word.get_or_insert_default().push(c),
        }
    }
    commands
        .into_iter()
        .find(|args| args.first().is_some_and(|first| first == app))
}
