//! One tool with its command: from the arguments to the answer.

use agent_surface::{Registry, ToolDef};
use cli_base::clap::{Arg, ArgAction, ArgMatches};
use cli_base::{App, CliError, Entry, Session, View};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use crate::command::{Paging, ToolCommand};
use crate::field::{Field, fields};
use crate::names::{Names, dashes, one_line};
use crate::request::{needs_token, request};
use crate::{line, view};

/// A tool, what the product says about it, and its fields.
pub(crate) struct Prepared<B: ?Sized + 'static> {
    pub tool: &'static ToolDef<B>,
    pub command: ToolCommand,
    /// The words of the command, with one space between them.
    pub words: String,
    pub fields: Vec<Field>,
    about: String,
    details: String,
    example: String,
}

/// Every tool of `registry`, in its order.
pub(crate) fn prepare<B: ?Sized>(
    app: &App,
    registry: &Registry<B>,
    commands: &[ToolCommand],
) -> Vec<Prepared<B>> {
    let of = |tool: &ToolDef<B>| {
        let command = commands.iter().find(|c| c.tool == tool.name);
        let command = command.copied().unwrap_or(ToolCommand::new(tool.name));
        let words = command.words.map_or_else(|| dashes(tool.name), one_line);
        (command, words)
    };
    let tools = registry.tools.iter();
    let names = tools.map(|t| (t.name, format!("{} {}", app.name, of(t).1)));
    let names = Names(names.collect());
    let tools = registry.tools.iter().map(|tool| {
        let (command, words) = of(tool);
        let fields = fields(tool, &command, &names);
        let mut details = names.replace(tool.description);
        if needs_token(tool) {
            details.push_str(&format!("\n\nIt needs a token: {} login", app.name));
        }
        let example = match tool.example_input() {
            Value::Object(input) => line::arguments(&fields, &input).unwrap_or_default(),
            _ => Vec::new(),
        };
        let start = format!("{} {words}", app.name);
        Prepared {
            tool,
            command,
            words,
            fields,
            about: one_line(tool.title),
            details,
            example: [vec![start], example].concat().join(" "),
        }
    });
    tools.collect()
}

impl<B: ?Sized> Prepared<B> {
    /// The command.
    pub(crate) fn entry(self) -> Entry {
        let switch = |name: &'static str, help: &'static str| {
            Arg::new(name)
                .long(name)
                .action(ArgAction::SetTrue)
                .help(help)
        };
        let effects = self.tool.effects;
        let mut args: Vec<Arg> = self.fields.iter().flat_map(Field::args).collect();
        if !effects.read_only {
            args.push(switch("dry-run", "Show the request and send nothing"));
        }
        if effects.destructive {
            args.push(switch("yes", "Answer yes to the question"));
        }
        let (words, about) = (self.words.clone(), self.about.clone());
        let details = self.details.clone();
        let examples = match self.command.examples {
            [] => vec![self.example.clone()],
            lines => lines.iter().map(|line| (*line).to_owned()).collect(),
        };
        let (output, token) = (self.tool.output_schema().to_value(), needs_token(self.tool));
        let run = move |session: &Session, matches: &ArgMatches| self.run(session, matches);
        let entry = Entry::new(words, about, run).details(details);
        let entry = entry.needs_token(token).output(output);
        let entry = match (effects.read_only, effects.destructive) {
            (_, true) => entry.removes(),
            (true, false) => entry.reads(),
            (false, false) => entry.changes(),
        };
        let entry = args.into_iter().fold(entry, Entry::arg);
        examples.into_iter().fold(entry, Entry::example)
    }

    fn run(&self, session: &Session, matches: &ArgMatches) -> Result<(), CliError> {
        let mut input = Map::new();
        for field in &self.fields {
            if let Some((key, value)) = field.given(matches)? {
                input.insert(key.to_owned(), value);
            }
        }
        let input = Value::Object(input);
        let call = request(self.tool, &input).map_err(|e| self.with_shown_name(e))?;
        let token = needs_token(self.tool);
        let effects = self.tool.effects;
        if !effects.read_only && matches.get_flag("dry-run") {
            return session.dry_run(&call, token);
        }
        if effects.destructive {
            if token {
                session.require_token()?;
            }
            session.confirm(&self.question(&input), matches.get_flag("yes"))?;
        }
        let data = session.call(&call, token)?;
        self.print(session, &input, &data)
    }

    /// The error of a path parameter starts with its name in the registry.
    fn with_shown_name(&self, mut error: CliError) -> CliError {
        for param in self.tool.rest.path_params {
            let rest = error.message.strip_prefix(param.name);
            let rest = rest.filter(|rest| rest.starts_with(' '));
            let field = self.fields.iter().find(|f| f.name == param.name);
            if let (Some(rest), Some(field)) = (rest, field) {
                error.message = format!("{}{rest}", field.shown());
                break;
            }
        }
        error
    }

    fn question(&self, input: &Value) -> String {
        let Some(question) = self.command.question else {
            let command = self
                .command_for(input)
                .unwrap_or_else(|| self.words.clone());
            return format!("{}: {command}. Continue?", self.about);
        };
        let mut out = String::new();
        let mut rest = question;
        // One pass, so a `{` inside a value stays as it is.
        while let Some((before, name, after)) = placeholder(rest) {
            out.push_str(before);
            let field = self.fields.iter().find(|f| f.name == name);
            let value = field.and_then(|f| f.value_in(input.as_object()?));
            out.push_str(&value.map_or_else(|| "(not given)".to_owned(), line::text));
            rest = after;
        }
        out + rest
    }

    /// The words and the arguments that give `input`.
    fn command_for(&self, input: &Value) -> Option<String> {
        let arguments = line::arguments(&self.fields, input.as_object()?)?;
        Some([vec![self.words.clone()], arguments].concat().join(" "))
    }

    fn print(&self, session: &Session, input: &Value, raw: &RawValue) -> Result<(), CliError> {
        let output = session.output();
        // The view gets clean text, and a cursor that was made clean is
        // another cursor: the next page reads the answer as it came.
        let data = (!output.is_json()).then(|| serde_json::from_str(raw.get()));
        let next = data.and_then(|data| self.next(session, input, &data.ok()?));
        output.print(raw, |data, layout| {
            let view = match self.command.view {
                Some(view) => view(data, layout),
                None => {
                    let form = view::Form {
                        columns: self.command.columns,
                        page: self.is_page(),
                        cursor: match self.command.paging {
                            Some(Paging::Next { output, .. }) => Some(output),
                            _ => None,
                        },
                        json: raw.get(),
                    };
                    view::generic(data, layout, &form)
                }
            };
            let view = if view == View::default() {
                view.note(format!("Done: {}", self.about))
            } else {
                view
            };
            next.into_iter().fold(view, View::note)
        })
    }

    /// The product said that the answer is a list.
    const fn is_page(&self) -> bool {
        self.command.paging.is_some() || !self.command.columns.is_empty()
    }

    /// The note with the command for the next page.
    fn next(&self, session: &Session, input: &Value, data: &Value) -> Option<String> {
        let paging = self.command.paging?;
        let field = self.fields.iter().find(|f| f.name == paging.input())?;
        let value = match paging {
            Paging::Next { output, .. } => match view::at(data, output) {
                None | Some(Value::Null) => return None,
                Some(Value::String(text)) if text.is_empty() => return None,
                Some(value) => value.clone(),
            },
            Paging::Offset { input: name, total } => {
                let shown = view::list(data, true)?.len() as u64;
                let before = input[name].as_u64().unwrap_or(0);
                let next = before.checked_add(shown)?;
                let total = view::at(data, total)?.as_u64()?;
                if shown == 0 || next >= total {
                    return None;
                }
                Value::from(next)
            }
        };
        let command = field.accepts(&value).then(|| {
            let mut input = input.clone();
            input[&paging.input()] = value;
            self.command_for(&input)
        });
        Some(match command.flatten() {
            Some(command) => format!("Next page: {}", session.command(&command)),
            None => "There is a next page, but its value cannot be written in a command. \
                     Use --json to read it"
                .to_owned(),
        })
    }
}

/// The text before the first `{name}`, the name, and the text after it.
pub(crate) fn placeholder(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once('{')?;
    let (name, after) = rest.split_once('}')?;
    Some((before, name, after))
}
