//! The results of `SendMessage` as A2A 1.0 writes them (ProtoJSON: field
//! names in lowerCamelCase, enums by their proto names, an empty optional
//! field left out): a finished `Task`, or a `Message` from the agent. The
//! tool output is embedded as the raw JSON that the tool wrote, so it keeps
//! its bytes, as in MCP and REST.
//!
//! Every identifier is 128 random bits from the host (`getrandom`), made
//! before the tool runs. There is no timestamp: the crate has no clock.

use serde::Serialize;
use serde_json::value::RawValue;

use crate::error::{ErrorBody, ToolError};

/// The random source: fills the buffer, or fails.
pub(crate) type Fill = fn(&mut [u8]) -> Result<(), ()>;

/// The random source of the host.
pub(crate) fn host_random(buf: &mut [u8]) -> Result<(), ()> {
    getrandom::fill(buf).map_err(drop)
}

/// A new identifier: 128 random bits as 32 lowercase hex digits.
pub(crate) fn new_id(fill: Fill) -> Result<String, ()> {
    let mut bytes = [0u8; 16];
    fill(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The identifiers of one task.
pub(crate) struct Ids {
    pub task: String,
    pub context: String,
    pub artifact: String,
    pub message: String,
}

const MEDIA_JSON: &str = "application/json";

/// One part of an answer.
#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum Part<'a> {
    /// A text part.
    Text { text: &'a str },
    /// A data part (`application/json`) of raw JSON.
    Data {
        data: &'a RawValue,
        #[serde(rename = "mediaType")]
        media_type: &'static str,
    },
}

impl<'a> Part<'a> {
    /// A data part of `data`.
    pub fn data(data: &'a RawValue) -> Self {
        Self::Data {
            data,
            media_type: MEDIA_JSON,
        }
    }
}

/// A message from the agent.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Message<'a> {
    pub message_id: &'a str,
    pub context_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<&'a str>,
    pub role: &'static str,
    pub parts: Vec<Part<'a>>,
}

#[derive(Serialize)]
struct Status<'a> {
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<Message<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Artifact<'a> {
    artifact_id: &'a str,
    name: &'a str,
    parts: [Part<'a>; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Task<'a> {
    id: &'a str,
    context_id: &'a str,
    status: Status<'a>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    artifacts: Vec<Artifact<'a>>,
}

/// The result of `SendMessage`: one of `task` and `message`.
#[derive(Serialize)]
enum SendResult<'a> {
    #[serde(rename = "task")]
    Task(Task<'a>),
    #[serde(rename = "message")]
    Message(Message<'a>),
}

fn raw(value: &impl Serialize) -> Result<Box<RawValue>, ()> {
    serde_json::value::to_raw_value(value).map_err(drop)
}

/// A completed task: one artifact of tool `name` with the output.
pub(crate) fn completed(ids: &Ids, name: &str, output: &RawValue) -> Result<Box<RawValue>, ()> {
    raw(&SendResult::Task(Task {
        id: &ids.task,
        context_id: &ids.context,
        status: Status {
            state: "TASK_STATE_COMPLETED",
            message: None,
        },
        artifacts: vec![Artifact {
            artifact_id: &ids.artifact,
            name,
            parts: [Part::data(output)],
        }],
    }))
}

/// A failed task: a status message with the text of the error and its
/// REST error object `{ "error": { "code", "message" } }`.
pub(crate) fn failed(ids: &Ids, err: &ToolError) -> Result<Box<RawValue>, ()> {
    #[derive(Serialize)]
    struct Failure {
        error: ErrorBody,
    }
    let detail = raw(&Failure {
        error: ErrorBody::from(err),
    })?;
    let text = format!("{}: {}", err.code, err.message);
    raw(&SendResult::Task(Task {
        id: &ids.task,
        context_id: &ids.context,
        status: Status {
            state: "TASK_STATE_FAILED",
            message: Some(Message {
                message_id: &ids.message,
                context_id: &ids.context,
                task_id: Some(&ids.task),
                role: "ROLE_AGENT",
                parts: vec![Part::Text { text: &text }, Part::data(&detail)],
            }),
        },
        artifacts: Vec::new(),
    }))
}

/// A message from the agent, outside any task.
pub(crate) fn message(message: Message<'_>) -> Result<Box<RawValue>, ()> {
    raw(&SendResult::Message(message))
}
