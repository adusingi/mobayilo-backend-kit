//! The A2A 1.0 methods. `SendMessage` runs one tool through
//! [`ToolDef::run`](crate::ToolDef) on the same backend as REST and MCP;
//! a text message gets a clarification. No task is kept, so the methods
//! that read, list or follow a task answer as the standard says for that.

use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::answer::{self, Fill, Ids, Part};
use super::error::{PUSH_NOTIFICATION_NOT_SUPPORTED, TASK_NOT_FOUND, UNSUPPORTED_OPERATION};
use super::error::{a2a, internal, invalid};
use super::message::{self, Ask, SkillCall};
use crate::binding::Access;
use crate::http::{Admission, Context};
use crate::registry::Registry;
use crate::rpc::{METHOD_NOT_FOUND, RpcError};
use crate::text::cut;
use crate::tool::Failed;

/// What a request needs to run a method.
pub(super) struct Call<'a, B: ?Sized + 'static> {
    pub registry: &'a Registry<B>,
    pub cx: &'a Context<'a, B>,
    /// The configured origin, for the link to the card.
    pub origin: &'a str,
    pub fill: Fill,
}

/// Why a method failed: a JSON-RPC error, or a token tool called without a
/// credential (HTTP 401 with the service challenge).
pub(super) enum Fail {
    Rpc(RpcError),
    NeedsToken(String),
}

impl From<RpcError> for Fail {
    fn from(err: RpcError) -> Self {
        Self::Rpc(err)
    }
}

/// Run `method`: its serialized result and the outcome code of the report.
pub(super) async fn call<B: ?Sized>(
    c: &Call<'_, B>,
    method: &str,
    params: &Map<String, Value>,
) -> Result<(Box<RawValue>, &'static str), Fail> {
    let refused = |code, why: &str| Err(Fail::Rpc(a2a(code, why, None)));
    match method {
        "SendMessage" => match message::read(params)? {
            Ask::Text(context) => clarification(c, context).map(|r| (r, "ok")),
            Ask::Skill(skill) => run(c, skill).await,
        },
        "GetTask" | "CancelTask" => refused(
            TASK_NOT_FOUND,
            "This server keeps no task: each SendMessage answers with a finished task",
        ),
        "ListTasks" => list_tasks(params).map(|r| (r, "ok")),
        "SendStreamingMessage" | "SubscribeToTask" => refused(
            UNSUPPORTED_OPERATION,
            "Streaming is not supported: SendMessage answers with a finished task",
        ),
        "GetExtendedAgentCard" => refused(UNSUPPORTED_OPERATION, "There is no extended agent card"),
        "CreateTaskPushNotificationConfig"
        | "GetTaskPushNotificationConfig"
        | "ListTaskPushNotificationConfigs"
        | "DeleteTaskPushNotificationConfig" => refused(
            PUSH_NOTIFICATION_NOT_SUPPORTED,
            "Push notifications are not supported: SendMessage answers with a finished task",
        ),
        _ => Err(Fail::Rpc(RpcError::new(
            METHOD_NOT_FOUND,
            format!("Method not found: {}", cut(method)),
        ))),
    }
}

/// `ListTasks`: always an empty page, with the page size of the request
/// (1 to 100, else 50).
fn list_tasks(params: &Map<String, Value>) -> Result<Box<RawValue>, Fail> {
    let size = match params.get("pageSize") {
        None | Some(Value::Null) => 50,
        Some(n) => match n.as_u64().filter(|n| (1..=100).contains(n)) {
            Some(n) => n,
            None => {
                return Err(
                    invalid("pageSize", "pageSize must be an integer from 1 to 100").into(),
                );
            }
        },
    };
    let page = json!({ "tasks": [], "nextPageToken": "", "pageSize": size, "totalSize": 0 });
    serde_json::value::to_raw_value(&page).map_err(|_| internal().into())
}

/// Protocol errors (unknown skill) are JSON-RPC errors; a token tool
/// without a credential is HTTP 401; input that does not fit the tool is
/// `-32602`; everything that the tool reports is a failed task.
async fn run<B: ?Sized>(
    c: &Call<'_, B>,
    s: SkillCall,
) -> Result<(Box<RawValue>, &'static str), Fail> {
    let field = format!("message.parts[{}].data", s.index);
    let Some(def) = c.registry.tool(&s.skill) else {
        let names: Vec<&str> = c.registry.tools.iter().map(|t| t.name).collect();
        let why = format!(
            "Unknown skill: {}. Skills: {}",
            cut(&s.skill),
            names.join(", ")
        );
        return Err(invalid(&format!("{field}.skill"), why).into());
    };
    if def.access == Access::Token && *c.cx.admission != Admission::Allowed {
        let how = c.registry.service.token.how;
        return Err(Fail::NeedsToken(format!(
            "{} needs a token: {how}",
            def.name
        )));
    }
    let new = || answer::new_id(c.fill).map_err(|()| Fail::Rpc(internal()));
    let ids = Ids {
        task: new()?,
        context: match s.context {
            Some(context) => context,
            None => new()?,
        },
        artifact: new()?,
        message: new()?,
    };
    let (result, outcome) = match def.run(c.cx.backend, s.input).await {
        Ok(output) => (answer::completed(&ids, def.name, &output), "ok"),
        Err(Failed::Input(e)) => return Err(invalid(&format!("{field}.input"), e.message).into()),
        Err(Failed::Tool(err)) => (answer::failed(&ids, &err), err.code),
    };
    Ok((result.map_err(|()| internal())?, outcome))
}

/// The answer to a message with text only: the skills, and one complete
/// example message. The skill is never guessed from the text.
fn clarification<B: ?Sized>(
    c: &Call<'_, B>,
    context: Option<String>,
) -> Result<Box<RawValue>, Fail> {
    let new = || answer::new_id(c.fill).map_err(|()| Fail::Rpc(internal()));
    let message_id = new()?;
    let context = match context {
        Some(context) => context,
        None => new()?,
    };
    let registry = c.registry;
    let card = format!("{}{}", c.origin, registry.service.paths.agent_card);
    let mut text = format!(
        "This agent runs one skill per message. Send a message with one data part \
         {{\"skill\": <skill id>, \"input\": <object>}} (mediaType application/json or none). \
         Text parts are context and are not read. The answer is a finished task: the output \
         of the skill is the data part of its artifact. The input schema of each skill is in \
         the skill-call extension of the agent card ({card}).\n\nSkills:\n"
    );
    for t in registry.tools {
        let token = if t.access == Access::Token {
            " (needs a token)"
        } else {
            ""
        };
        text.push_str(&format!("- {}{token}: {}\n", t.name, t.title));
    }
    text.push_str("\nAn example message follows.");
    let example = match registry.tools.first() {
        Some(t) => {
            let example = json!({
                "messageId": "example-1",
                "role": "ROLE_USER",
                "parts": [{ "data": { "skill": t.name, "input": t.example_input() } }],
            });
            Some(serde_json::value::to_raw_value(&example).map_err(|_| internal())?)
        }
        None => None,
    };
    let mut parts = vec![Part::Text { text: &text }];
    if let Some(example) = &example {
        parts.push(Part::data(example));
    }
    let message = answer::Message {
        message_id: &message_id,
        context_id: &context,
        task_id: None,
        role: "ROLE_AGENT",
        parts,
    };
    answer::message(message).map_err(|()| internal().into())
}
