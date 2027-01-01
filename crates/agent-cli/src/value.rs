//! From the arguments that a person gave to the value of an input field.

use cli_base::CliError;
use cli_base::clap::ArgMatches;
use cli_base::clap::parser::ValueSource;
use serde_json::Value;

use crate::field::Field;
use crate::scan::{exact, is_same};
use crate::schema::Kind;

impl Field {
    /// The name in the tool input and the value that the person gave, or
    /// `None`.
    pub(crate) fn given(&self, matches: &ArgMatches) -> Result<Option<(&str, Value)>, CliError> {
        let Some(value) = self.value(matches)? else {
            return Ok(None);
        };
        match (&self.keys[..], &value) {
            ([id, slug], Value::String(text)) => self.id_or_slug(id, slug, text).map(Some),
            _ => Ok(Some((&self.name, value))),
        }
    }

    /// Digits are the number `id`, everything else is the text `slug`: the
    /// rule of the router. The router reads `007` as the record 7, and a
    /// person can mean another one, so that is an error.
    fn id_or_slug<'a>(
        &self,
        id: &'a str,
        slug: &'a str,
        text: &str,
    ) -> Result<(&'a str, Value), CliError> {
        let digits = text.bytes().all(|b| b.is_ascii_digit());
        match text.parse::<u64>() {
            Ok(number) if digits && number.to_string() != text => Err(CliError::usage(format!(
                "{} cannot be {text}: the server would read it as the id {number}",
                self.shown()
            ))
            .hint(format!(
                "For the record with the id {number}, give {number}"
            ))),
            Ok(number) if digits => Ok((id, number.into())),
            _ => Ok((slug, text.into())),
        }
    }

    fn value(&self, matches: &ArgMatches) -> Result<Option<Value>, CliError> {
        if self.clear && matches.get_flag(&self.clear_flag()) {
            return Ok(Some(match self.kind {
                Kind::List(_) => Value::Array(Vec::new()),
                _ => Value::Null,
            }));
        }
        let id = self.flag.as_str();
        if matches.value_source(id) != Some(ValueSource::CommandLine) {
            return Ok(None);
        }
        if let Kind::List(kind) = &self.kind {
            return Ok(Some(Value::Array(read(matches, id, kind))));
        }
        let value = read(matches, id, &self.kind).pop();
        let (Kind::Json, Some(Value::String(text))) = (&self.kind, &value) else {
            return Ok(value);
        };
        exact(text)
            .map(Some)
            .map_err(|e| CliError::usage(format!("{} {e}", self.shown())))
    }
}

/// The values of one argument with the types of its parser.
fn read(matches: &ArgMatches, id: &str, kind: &Kind) -> Vec<Value> {
    fn all<T: Clone + Send + Sync + Into<Value> + 'static>(m: &ArgMatches, id: &str) -> Vec<Value> {
        let values = m.get_many::<T>(id).into_iter().flatten();
        values.cloned().map(Into::into).collect()
    }
    match kind {
        Kind::Count => all::<u64>(matches, id),
        Kind::Integer => all::<i64>(matches, id),
        Kind::Number => all::<f64>(matches, id),
        Kind::YesNo => all::<bool>(matches, id),
        Kind::Text | Kind::Choice(_) | Kind::Json | Kind::List(_) => all::<String>(matches, id),
    }
}

/// A number that JSON can hold: not `NaN` and not `inf`, and no digit is lost.
pub(crate) fn number(text: &str) -> Result<f64, String> {
    let number = text.parse::<f64>().ok().filter(|n| n.is_finite());
    let number = number.ok_or_else(|| "it is not a number".to_owned())?;
    let sent = Value::from(number).to_string();
    if is_same(&sent, text.trim_start_matches('+')) {
        Ok(number)
    } else {
        Err(format!("it would be sent as {sent}"))
    }
}
