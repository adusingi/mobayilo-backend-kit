//! The input fields of a tool as arguments of a command, and back.

use agent_surface::{Param, ParamKind, RestInput, ToolDef};
use cli_base::clap::builder::PossibleValuesParser;
use cli_base::clap::{Arg, ArgAction, value_parser};
use serde_json::{Map, Value};

use crate::command::ToolCommand;
use crate::names::{Names, dashes};
use crate::scan::Order;
use crate::schema::{Kind, kind};
use crate::value::number;

/// The most bytes of a value for the next page: an agent reads the command.
const LONGEST: usize = 4096;

/// One input field of a tool.
#[derive(Debug, Clone)]
pub(crate) struct Field {
    /// The name in the registry.
    pub name: String,
    /// The names in the tool input: the name, or `id` and `slug` for a path
    /// parameter that is one of them.
    pub keys: Vec<String>,
    /// The name on the command line, without dashes in front.
    pub flag: String,
    help: String,
    pub kind: Kind,
    pub required: bool,
    default: Option<Value>,
    /// It is in the JSON body, and it can be `null`.
    pub nullable: bool,
    /// It has a `--clear-` flag.
    pub clear: bool,
    /// The place of a positional field, from 1.
    pub index: Option<usize>,
}

/// Every input field of `tool`: the path, the query, then the body in the
/// order of the example.
pub(crate) fn fields<B: ?Sized>(
    tool: &ToolDef<B>,
    command: &ToolCommand,
    names: &Names,
) -> Vec<Field> {
    let schema = tool.input_schema();
    let schema = schema.as_value();
    let make = |name: &str, help: &str, kind: Kind, required: bool, nullable: bool| {
        let renamed = command.rename.iter().find(|(field, _)| *field == name);
        let index = command.positional.iter().position(|field| *field == name);
        let list = matches!(kind, Kind::List(_));
        Field {
            name: name.to_owned(),
            keys: vec![name.to_owned()],
            flag: renamed.map_or_else(|| dashes(name), |(_, flag)| (*flag).to_owned()),
            help: names.replace(help),
            kind,
            required,
            default: schema["properties"][name].get("default").cloned(),
            nullable,
            clear: command.clear.contains(&name) || ((list || nullable) && required),
            index: index.map(|index| index + 1),
        }
    };
    let param = |param: &Param, required: bool| {
        let in_schema = kind(schema, &schema["properties"][param.name]).0;
        let kind = match (param.kind, in_schema) {
            (ParamKind::Integer, _) => Kind::Count,
            (ParamKind::Text, Kind::Choice(texts)) => Kind::Choice(texts),
            _ => Kind::Text,
        };
        let mut field = make(param.name, param.description, kind, required, false);
        if param.kind == ParamKind::IdOrSlug {
            field.keys = vec!["id".to_owned(), "slug".to_owned()];
        }
        field
    };
    let in_path = tool.rest.path_params.iter().map(|p| param(p, true));
    let mut fields: Vec<Field> = in_path.collect();
    match tool.rest.input {
        RestInput::Query(params) => fields.extend(params.iter().map(|p| param(p, p.required))),
        RestInput::JsonBody => {
            let required = schema["required"].as_array();
            let in_path = |name: &str| fields.iter().any(|f| f.keys.iter().any(|key| key == name));
            let all = schema["properties"].as_object().into_iter().flatten();
            let mut body: Vec<Field> = all
                .filter(|(name, _)| !in_path(name))
                .map(|(name, node)| {
                    let (kind, nullable) = kind(schema, node);
                    let help = node["description"].as_str().unwrap_or_default();
                    let required = required.is_some_and(|all| all.iter().any(|one| one == name));
                    make(name, help, kind, required, nullable)
                })
                .collect();
            let order = Order::read(tool.example);
            body.sort_by_key(|field| (!field.required, order.place(&field.name)));
            fields.extend(body);
        }
    }
    fields
}

impl Field {
    /// The value of this field in a tool input.
    pub(crate) fn value_in<'a>(&self, input: &'a Map<String, Value>) -> Option<&'a Value> {
        let mut values = self.keys.iter().filter_map(|key| input.get(key));
        let first = values.clone().next();
        values.find(|v| !v.is_null()).or(first)
    }

    /// As the help shows it: `--title` or `<title>`.
    pub(crate) fn shown(&self) -> String {
        match self.index {
            Some(_) => format!("<{}>", self.flag),
            None => format!("--{}", self.flag),
        }
    }

    /// The server can give this value to the field, for the next page. A
    /// number that is not whole, or too large, was changed when it was read.
    pub(crate) fn accepts(&self, value: &Value) -> bool {
        match self.kind {
            Kind::Count => value.is_u64(),
            Kind::Integer => value.is_i64(),
            Kind::Text => match value.as_str() {
                Some(text) => text.len() <= LONGEST,
                None => value.is_u64() || value.is_i64(),
            },
            _ => false,
        }
    }

    pub(crate) fn clear_flag(&self) -> String {
        format!("clear-{}", self.flag)
    }

    /// The names of its arguments.
    pub(crate) fn flags(&self) -> impl Iterator<Item = String> {
        let clear = self.clear.then(|| self.clear_flag());
        std::iter::once(self.flag.clone()).chain(clear)
    }

    /// The arguments of the command for this field.
    pub(crate) fn args(&self) -> Vec<Arg> {
        let arg = Arg::new(self.flag.clone())
            .value_name(
                if self.kind == Kind::Json {
                    "json"
                } else {
                    &self.flag
                }
                .to_owned(),
            )
            .required(self.required);
        let arg = match self.index {
            Some(index) => arg.index(index),
            None => arg.long(self.flag.clone()),
        };
        let arg = self.default_of(self.parser(arg));
        let Some(clear) = self.clear.then(|| self.clear_flag()) else {
            return vec![arg];
        };
        let what = match self.kind {
            Kind::List(_) => "an empty list",
            _ => "null",
        };
        let clear = Arg::new(clear.clone())
            .long(clear)
            .action(ArgAction::SetTrue)
            .conflicts_with(self.flag.clone())
            .help(format!("Clear {}: send {what}", self.shown()));
        vec![arg, clear]
    }

    fn parser(&self, arg: Arg) -> Arg {
        let (kind, arg) = match &self.kind {
            Kind::List(kind) if self.index.is_some() => (&**kind, arg.num_args(1..)),
            Kind::List(kind) => (&**kind, arg.action(ArgAction::Append)),
            kind => (kind, arg),
        };
        match kind {
            Kind::Count => arg.value_parser(value_parser!(u64)),
            Kind::Integer => arg
                .value_parser(value_parser!(i64))
                .allow_negative_numbers(true),
            Kind::Number => arg.value_parser(number).allow_negative_numbers(true),
            Kind::YesNo if self.index.is_none() => arg
                .value_parser(value_parser!(bool))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("true"),
            Kind::YesNo => arg.value_parser(value_parser!(bool)),
            Kind::Choice(texts) => arg.value_parser(PossibleValuesParser::new(texts)),
            Kind::Text | Kind::Json | Kind::List(_) => arg,
        }
    }

    /// Shows the default of the schema. It is never sent: the server has it.
    fn default_of(&self, arg: Arg) -> Arg {
        let text = self.default.as_ref().map(crate::line::text);
        match (text, &self.kind) {
            (Some(text), Kind::List(_) | Kind::Json) if text != "[]" && text != "{}" => {
                arg.help(format!("{} [default: {text}]", self.help))
            }
            (Some(text), Kind::Text | Kind::Count | Kind::Integer | Kind::Number | Kind::YesNo)
                if !text.is_empty() && !self.required =>
            {
                arg.help(self.help.clone()).default_value(text)
            }
            (Some(text), Kind::Choice(all)) if all.contains(&text) && !self.required => {
                arg.help(self.help.clone()).default_value(text)
            }
            _ => arg.help(self.help.clone()),
        }
    }
}
