//! The params of an A2A `SendMessage` (`SendMessageRequest`), read once:
//! a skill call (exactly one data part `{ "skill", "input" }`) or a message
//! with text only. The dispatcher, the usage report, `Registry::target` and
//! `testkit::check` all read a message with this code.
//!
//! A data part is a `google.protobuf.Value`, so a protobuf client (the SDK
//! of the standard) sends every number as a double: `2` arrives as `2.0`.
//! The input reads an exact integer double as an integer ([`integral`]).
//!
//! A2A 1.0 has no field that names a skill, so the data part is the form of
//! the `skill-call/v1` card extension. Every part with another media type
//! is refused, so that a form that the standard agrees on later can be
//! accepted beside this one without a change of meaning.

use serde_json::{Map, Value};

use super::error::{CONTENT_TYPE_NOT_SUPPORTED, PUSH_NOTIFICATION_NOT_SUPPORTED, TASK_NOT_FOUND};
use super::error::{a2a, invalid};
use crate::rpc::RpcError;
use crate::text::cut;

/// What a valid message asks for.
pub(crate) enum Ask {
    /// Text only: a clarification answers it. The client's `contextId`.
    Text(Option<String>),
    /// A skill call.
    Skill(SkillCall),
}

/// One data part that names a skill.
pub(crate) struct SkillCall {
    /// The index of the data part in `message.parts`.
    pub index: usize,
    /// The skill id: a registry tool name, or not.
    pub skill: String,
    /// The input object (`{}` when absent).
    pub input: Value,
    /// The client's `contextId`, given back unchanged.
    pub context: Option<String>,
}

/// The skill of the one data part of the message, without the other
/// checks: what the report and `Registry::target` name. When [`read`]
/// accepts the message, its skill is this one.
pub(crate) fn skill(params: &Map<String, Value>) -> Option<&str> {
    let parts = params.get("message")?.get("parts")?.as_array()?;
    let mut data = parts
        .iter()
        .filter_map(|p| p.get("data").filter(|d| !d.is_null()));
    let only = data.next()?;
    if data.next().is_some() {
        return None;
    }
    only.get("skill")?.as_str()
}

/// Read the params of `SendMessage`.
pub(crate) fn read(params: &Map<String, Value>) -> Result<Ask, RpcError> {
    let Some(message) = params.get("message").and_then(Value::as_object) else {
        return Err(invalid(
            "message",
            "params.message must be a Message object",
        ));
    };
    if !matches!(message.get("messageId"), Some(Value::String(id)) if !id.is_empty()) {
        return Err(invalid(
            "message.messageId",
            "message.messageId must be a non-empty text",
        ));
    }
    if message.get("role").and_then(Value::as_str) != Some("ROLE_USER") {
        return Err(invalid("message.role", "message.role must be ROLE_USER"));
    }
    let parts = match message.get("parts") {
        Some(Value::Array(parts)) if !parts.is_empty() => parts,
        _ => {
            return Err(invalid(
                "message.parts",
                "message.parts must hold at least one part",
            ));
        }
    };
    if text_field(message, "taskId")?.is_some() {
        let why = "This server keeps no task: send a new message without taskId; \
                   each SendMessage answers with a finished task";
        return Err(a2a(TASK_NOT_FOUND, why, None));
    }
    let context = text_field(message, "contextId")?;
    match params.get("configuration") {
        None | Some(Value::Null) => {}
        Some(Value::Object(config)) => {
            if config
                .get("taskPushNotificationConfig")
                .is_some_and(|c| !c.is_null())
            {
                let why = "Push notifications are not supported: the answer is a finished task";
                return Err(a2a(PUSH_NOTIFICATION_NOT_SUPPORTED, why, None));
            }
        }
        Some(_) => return Err(invalid("configuration", "configuration must be an object")),
    }
    let mut data = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if let Some(found) = part_data(index, part)? {
            data.push((index, found));
        }
    }
    match data.as_slice() {
        [] => Ok(Ask::Text(context)),
        [(index, found)] => skill_call(*index, found, context),
        more => Err(invalid(
            "message.parts",
            format!(
                "Send exactly one data part; this message has {}",
                more.len()
            ),
        )),
    }
}

/// A text field of the message: absent, `null` and `""` are unset (proto3).
fn text_field(message: &Map<String, Value>, key: &str) -> Result<Option<String>, RpcError> {
    match message.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(invalid(
            &format!("message.{key}"),
            format!("message.{key} must be a text"),
        )),
    }
}

/// Check part `index`: the `data` of a data part, `None` for a text part.
fn part_data(index: usize, part: &Value) -> Result<Option<&Value>, RpcError> {
    let field = format!("message.parts[{index}]");
    let Some(part) = part.as_object() else {
        return Err(invalid(&field, format!("{field} must be a Part object")));
    };
    let present = |key: &str| part.get(key).is_some_and(|v| !v.is_null());
    let kinds: Vec<&str> = ["text", "raw", "url", "data"]
        .into_iter()
        .filter(|k| present(k))
        .collect();
    let [kind] = kinds.as_slice() else {
        let why = format!("{field} must hold exactly one of text, raw, url and data");
        return Err(invalid(&field, why));
    };
    let media = match part.get("mediaType") {
        None | Some(Value::Null) => None,
        Some(Value::String(m)) if m.is_empty() => None,
        Some(Value::String(m)) => Some(m.as_str()),
        Some(_) => return Err(invalid(&field, format!("{field}.mediaType must be a text"))),
    };
    let allowed = match *kind {
        "text" if !part["text"].is_string() => {
            return Err(invalid(&field, format!("{field}.text must be a text")));
        }
        "text" => "text/plain",
        "data" => "application/json",
        _ => {
            let why = format!(
                "{field}: raw and url parts are not supported; send one data part (application/json)"
            );
            return Err(a2a(CONTENT_TYPE_NOT_SUPPORTED, why, None));
        }
    };
    if let Some(media) = media
        && essence(media) != allowed
    {
        let why = format!(
            "{field}: the media type {:?} is not supported here; a {kind} part is {allowed}",
            cut(media)
        );
        return Err(a2a(CONTENT_TYPE_NOT_SUPPORTED, why, None));
    }
    Ok((*kind == "data").then(|| &part["data"]))
}

/// The media type without its parameters, in lowercase.
fn essence(media: &str) -> String {
    media
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// The data part `{ "skill", "input" }`, and nothing else in it.
fn skill_call(index: usize, data: &Value, context: Option<String>) -> Result<Ask, RpcError> {
    let field = format!("message.parts[{index}].data");
    let shape = || {
        let why = format!("{field} must be {{\"skill\": <skill id>, \"input\": <object>}}");
        invalid(&field, why)
    };
    let data = data.as_object().ok_or_else(shape)?;
    if let Some(extra) = data
        .keys()
        .find(|k| !matches!(k.as_str(), "skill" | "input"))
    {
        let why = format!(
            "{field} holds only skill and input, not {:?}: the arguments go in input",
            cut(extra)
        );
        return Err(invalid(&field, why));
    }
    let Some(Value::String(skill)) = data.get("skill") else {
        return Err(invalid(
            &format!("{field}.skill"),
            format!("{field}.skill must be a skill id"),
        ));
    };
    let input = match data.get("input") {
        None | Some(Value::Null) => Value::Object(Map::new()),
        Some(input @ Value::Object(_)) => integral(input.clone()),
        Some(_) => {
            return Err(invalid(
                &format!("{field}.input"),
                format!("{field}.input must be an object"),
            ));
        }
    };
    Ok(Ask::Skill(SkillCall {
        index,
        skill: skill.clone(),
        input,
        context,
    }))
}

/// The largest integer below which every integer is exact as a double (2^53).
const EXACT: f64 = 9_007_199_254_740_992.0;

/// `value` with every double that has no fraction and is below 2^53 (in
/// absolute value) as an integer, so that a typed input reads `2.0` from a
/// protobuf client as `2`. Any other number stays as it is: a larger
/// double may have lost digits, and an integer field refuses it.
pub(crate) fn integral(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            #[allow(clippy::cast_possible_truncation)]
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < EXACT => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(integral).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, integral(v))).collect())
        }
        other => other,
    }
}
