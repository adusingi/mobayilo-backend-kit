//! What a token may do: the step between the caller and the tool (README of
//! `api-tokens`, "Permissions").

use crate::tools::{Notes, REGISTRY};
use agent_surface::{Access, Admission, Answer, Context, Request};
use api_tokens::sql::ActiveToken;

/// The permission that each token tool needs. No answer: no token runs it.
pub fn permission_of(tool: &str) -> Option<&'static str> {
    match tool {
        "save_note" => Some("write"),
        "publish_note" => Some("publish"),
        _ => None,
    }
}

/// `None`: the token may run the tool. Else the challenge of the 403.
fn refusal(token: &ActiveToken, needed: Option<&str>) -> Option<String> {
    const MISSING: &str = "Bearer error=\"insufficient_scope\"";
    match needed {
        Some(name) if token.allows(name) => None,
        Some(name) => Some(format!("{MISSING}, scope=\"{name}\"")),
        None => Some(MISSING.to_owned()),
    }
}

/// Runs the request when the token has the permission of its tool.
pub async fn answer(
    notes: &Notes,
    request: &Request,
    mut admission: Admission,
    token: Option<&ActiveToken>,
) -> Option<Answer> {
    let tool = REGISTRY.target(request);
    let tool = tool.filter(|tool| tool.access != Access::Public);
    let refused = match (token, tool) {
        (Some(token), Some(tool)) => refusal(token, permission_of(tool.name)),
        _ => None,
    };
    if refused.is_some() {
        admission = Admission::Forbidden;
    }
    let cx = Context {
        backend: notes,
        admission: &admission,
        allowed_origins: &[],
    };
    let mut answer = REGISTRY.handle(request, &cx).await?;
    if let Some(challenge) = refused {
        answer.response = answer.response.header("www-authenticate", challenge);
    }
    Some(answer)
}
