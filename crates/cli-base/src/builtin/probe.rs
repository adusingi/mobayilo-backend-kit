//! What `login`, `status` and `doctor` find out about the server and the
//! token.

use serde_json::{Map, Value};

use crate::client::ApiCall;
use crate::error::{CliError, Exit};
use crate::plain;
use crate::session::Session;
use crate::token::{Token, safe};

/// The facts of one look at the server.
pub(super) struct Probe {
    /// The server answered, with any answer.
    pub reachable: Result<(), CliError>,
    /// The token of this run.
    pub token: Result<Option<Token>, CliError>,
    /// What the server says about the token. `None`: it was not asked.
    pub info: Option<Result<Value, CliError>>,
}

impl Probe {
    /// Asks the server about the token, or only for any answer when there is
    /// no token or no route for it.
    pub(super) fn take(session: &Session) -> Self {
        let token = session.token();
        if let (Ok(Some(found)), Some(route)) = (&token, session.app().token_route) {
            let info = describe_token(session, route, found);
            return Self {
                reachable: reachable(info.as_ref().err()),
                token,
                info: Some(info),
            };
        }
        let answer = session.send(&ApiCall::get("/"), None);
        Self {
            reachable: reachable(answer.as_ref().err()),
            token,
            info: None,
        }
    }

    /// `none`, `accepted`, `refused`, `no permission` (the token is good, and
    /// may not read this route), `not valid` (not the shape of a token) or
    /// `not checked`.
    pub(super) fn token_state(&self) -> &'static str {
        match (&self.token, &self.info) {
            (Ok(None), _) => "none",
            (Err(e), _) if e.exit == Exit::Token => "not valid",
            (_, Some(Ok(_))) => "accepted",
            (_, Some(Err(e))) if e.permission.is_some() => "no permission",
            (_, Some(Err(e))) if e.exit == Exit::Token => "refused",
            _ => "not checked",
        }
    }
}

/// An error with a status is an answer, so the server can be reached.
fn reachable(error: Option<&CliError>) -> Result<(), CliError> {
    match error {
        Some(e) if e.exit == Exit::Network && e.status.is_none() => Err(e.clone()),
        _ => Ok(()),
    }
}

/// What the server says about `token`, as plain text with no token in it.
pub(super) fn describe_token(
    session: &Session,
    route: &str,
    token: &Token,
) -> Result<Value, CliError> {
    let raw = session.send(&ApiCall::get(route), Some(token))?;
    let value = serde_json::from_str(raw.get())
        .map_err(|e| CliError::network(format!("The answer about the token: {e}")))?;
    Ok(clean(&value, session.app().token_prefix))
}

fn clean(value: &Value, prefix: &str) -> Value {
    match value {
        Value::String(text) => safe(text, prefix).into(),
        Value::Array(items) => items.iter().map(|v| clean(v, prefix)).collect(),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, v)| (safe(key, prefix), clean(v, prefix)))
                .collect::<Map<_, _>>(),
        ),
        other => other.clone(),
    }
}

/// The simple fields of the description, one on each line.
pub(super) fn info_lines(info: Option<&Value>) -> String {
    let Some(Value::Object(map)) = info.map(plain::value) else {
        return String::new();
    };
    let mut text = String::new();
    for (key, value) in map {
        let value = match value {
            Value::String(text) => text,
            Value::Number(_) | Value::Bool(_) => value.to_string(),
            Value::Array(items) if items.iter().all(Value::is_string) => {
                let items: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
                items.join(", ")
            }
            _ => continue,
        };
        text.push_str(&format!("\n  {key}: {value}"));
    }
    text
}
