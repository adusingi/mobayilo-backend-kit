//! The A2A view against the registry: the card lists the endpoint, the
//! `skill-call` extension holds the MCP input schema of every skill, and
//! every example (of the card and of `llms.txt`) is read by the code of the
//! endpoint as a call of its tool with the example input.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::llms::{Call, sh_block_after, shell_words};
use super::views::Documents;
use crate::a2a::{Ask, PROTOCOL_BINDING, PROTOCOL_VERSION, VERSION_HEADER, integral, read_message};
use crate::registry::Registry;
use crate::rpc::envelope::{self, Message};
use crate::tool::ToolDef;
use crate::views::{A2A_EXAMPLE, EXTENSION_BASE, SKILL_CALL};

/// Check the A2A view of `registry` in `d`.
pub(super) fn check<B: ?Sized>(registry: &Registry<B>, d: &Documents, problems: &mut Vec<String>) {
    let url = format!("{}{}", d.origin, registry.service.paths.a2a);
    let want = json!([{
        "url": url,
        "protocolBinding": PROTOCOL_BINDING,
        "protocolVersion": PROTOCOL_VERSION,
    }]);
    if d.card["supportedInterfaces"] != want {
        problems.push(format!(
            "the A2A card does not list {url} ({PROTOCOL_BINDING} {PROTOCOL_VERSION}) as its one interface"
        ));
    }
    schemas(registry, d, problems);
    let skills = d.card["skills"].as_array().cloned().unwrap_or_default();
    if skills.len() == registry.tools.len() {
        for (t, skill) in registry.tools.iter().zip(&skills) {
            example(t, skill, problems);
        }
    }
    llms(registry, d, &url, problems);
}

/// The `skill-call` extension holds, for each tool, the MCP input schema.
fn schemas<B: ?Sized>(registry: &Registry<B>, d: &Documents, problems: &mut Vec<String>) {
    let uri = format!("{EXTENSION_BASE}/{SKILL_CALL}/v1");
    let extensions = d.card["capabilities"]["extensions"].as_array();
    let Some(ext) = extensions.and_then(|e| e.iter().find(|x| x["uri"] == uri.as_str())) else {
        problems.push(format!("the A2A card does not declare the extension {uri}"));
        return;
    };
    let empty = Map::new();
    let found = ext["params"]["inputSchemas"].as_object().unwrap_or(&empty);
    let got: BTreeSet<&str> = found.keys().map(String::as_str).collect();
    let want: BTreeSet<&str> = registry.tools.iter().map(|t| t.name).collect();
    if got != want {
        problems.push(format!(
            "the skill-call extension has schemas for {got:?}, the registry {want:?}"
        ));
        return;
    }
    for (t, mcp) in registry.tools.iter().zip(&d.mcp) {
        if found[t.name] != mcp["inputSchema"] {
            problems.push(format!(
                "{}: the skill-call input schema differs from MCP",
                t.name
            ));
        }
    }
}

/// The skill's one example is a data part that calls `t` with its example.
fn example<B: ?Sized>(t: &ToolDef<B>, skill: &Value, problems: &mut Vec<String>) {
    let n = t.name;
    let examples = skill["examples"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let [Value::String(text)] = examples else {
        problems.push(format!("{n}: the A2A skill needs exactly one example"));
        return;
    };
    let Ok(data) = serde_json::from_str::<Value>(text) else {
        problems.push(format!("{n}: the A2A example is not JSON: {text}"));
        return;
    };
    let message =
        json!({ "messageId": "testkit", "role": "ROLE_USER", "parts": [{ "data": data }] });
    let mut params = Map::new();
    params.insert("message".into(), message);
    if let Some(problem) = calls(&params, t) {
        problems.push(format!("{n}: the A2A example {text} {problem}"));
    }
}

/// `None` when the endpoint reads `params` as a call of `t` with its
/// example input; else what it reads instead. The example is compared after
/// the rule of the endpoint for integral doubles (`1.0` is read as `1`).
fn calls<B: ?Sized>(params: &Map<String, Value>, t: &ToolDef<B>) -> Option<String> {
    let want = t.example_input();
    match read_message(params) {
        Ok(Ask::Skill(s)) if s.skill == t.name && s.input == integral(want.clone()) => None,
        Ok(Ask::Skill(s)) => Some(format!(
            "calls {} with {}, not {} with {want}",
            s.skill, s.input, t.name
        )),
        Ok(Ask::Text(_)) => Some("names no skill".to_owned()),
        Err(e) => Some(format!("is refused: {}", e.message)),
    }
}

/// The `llms.txt` example: a POST to the endpoint with `A2A-Version: 1.0`
/// whose body calls the first tool with its example.
fn llms<B: ?Sized>(registry: &Registry<B>, d: &Documents, url: &str, problems: &mut Vec<String>) {
    let Some(first) = registry.tools.first() else {
        return;
    };
    let line = sh_block_after(&d.llms, A2A_EXAMPLE);
    let Some(call) = line
        .and_then(shell_words)
        .and_then(|w| Call::of(&w, &d.origin))
    else {
        problems.push("llms.txt has no A2A example that the shell reads".to_owned());
        return;
    };
    let version = format!("{VERSION_HEADER}: {PROTOCOL_VERSION}");
    let path = url.strip_prefix(&d.origin).unwrap_or(url);
    if call.target != path
        || !call
            .headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case(&version))
    {
        problems.push(format!(
            "the llms.txt A2A example is not a call of {url} with {version}"
        ));
        return;
    }
    let problem = match envelope::parse(call.body.as_bytes()) {
        Ok(Message::Request(c)) if c.method == "SendMessage" => calls(&c.params, first),
        _ => Some("is not a JSON-RPC SendMessage request".to_owned()),
    };
    if let Some(problem) = problem {
        problems.push(format!("the llms.txt A2A example {problem}"));
    }
}
