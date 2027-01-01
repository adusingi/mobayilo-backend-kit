//! The permission step, over REST, MCP and A2A with a small registry. The
//! whole way with real tokens is in `examples/agent-worker`.
#![allow(clippy::unwrap_used)]

use super::{Caller, tests};
use agent_surface::{
    Access, Admission, Answer, Effects, Method, Paths, Registry, Request, Rest, Service, TokenHelp,
    Tool, ToolDef, ToolError,
};
use api_tokens::TokenFormat;
use futures_util::FutureExt;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::Cell;

/// The backend counts the calls that ran.
type Ran = Cell<u32>;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Serialize, JsonSchema)]
struct Done {}

/// A tool with this name and access at `POST /api/v1/<name>`.
macro_rules! tool {
    ($type:ident, $name:literal, $access:expr) => {
        struct $type;
        impl Tool<Ran> for $type {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $name;
            const DESCRIPTION: &'static str = $name;
            const ACCESS: Access = $access;
            const REST: Rest = Rest::body(Method::Post, concat!("/api/v1/", $name), &[]);
            const EFFECTS: Effects = Effects::WRITE;
            const TAGS: &'static [&'static str] = &[];
            const EXAMPLE: &'static str = "{}";
            type Input = Nothing;
            type Output = Done;
            async fn call(ran: &Ran, _input: Nothing) -> Result<Done, ToolError> {
                ran.set(ran.get() + 1);
                Ok(Done {})
            }
        }
    };
}
tool!(Look, "look", Access::Public);
tool!(Save, "save", Access::Token);
tool!(New, "a_new_tool", Access::Token);

static TOOLS: [ToolDef<Ran>; 3] = [
    ToolDef::of::<Look>(),
    ToolDef::of::<Save>(),
    ToolDef::of::<New>(),
];
static REGISTRY: Registry<Ran> = Registry::new(
    Service {
        name: "test",
        title: "Test",
        version: "1",
        summary: "",
        instructions: "",
        provider: None,
        links: &[],
        token: TokenHelp {
            how: "",
            variable: "TOKEN",
            challenge: "Bearer realm=\"test\"",
        },
        paths: Paths::DEFAULT,
    },
    &TOOLS,
);

/// Nobody wrote an answer for `a_new_tool`.
fn permission_of(tool: &str) -> Option<&'static str> {
    (tool == "save").then_some("write")
}

fn with_token(permissions: &str) -> Caller {
    let format = TokenFormat::new("app_live_").unwrap();
    let presented = format.parse(tests::TOKEN).unwrap();
    Caller {
        admission: Admission::Allowed,
        token: Some(tests::active(&presented, permissions)),
    }
}

fn post(path: &str, body: &str) -> Request {
    Request::new("POST", "https://app.example", path).with_body(body)
}

fn mcp(tool: &str) -> Request {
    let call =
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"TOOL","arguments":{}}}"#;
    post("/mcp", &call.replace("TOOL", tool))
}

/// A call of `tool` over REST, MCP and A2A.
fn calls(tool: &str) -> [Request; 3] {
    let a2a = r#"{"jsonrpc":"2.0","id":1,"method":"SendMessage","params":{"message":{"messageId":"1","role":"ROLE_USER","parts":[{"data":{"skill":"TOOL"}}]}}}"#;
    [
        post(&format!("/api/v1/{tool}"), "{}"),
        mcp(tool),
        post("/a2a", &a2a.replace("TOOL", tool)).with_header("A2A-Version", "1.0"),
    ]
}

/// The status, the challenge, and how many tools ran.
fn send(caller: &Caller, request: &Request) -> (u16, Option<String>, u32) {
    let ran = Ran::default();
    let answer = caller.answer(&REGISTRY, request, &ran, &[], permission_of);
    let Answer { response, .. } = answer.now_or_never().unwrap().unwrap();
    let challenge = response.header_value("www-authenticate");
    (response.status, challenge.map(str::to_owned), ran.get())
}

#[test]
fn a_token_runs_a_tool_only_with_its_permission() {
    let missing = "Bearer error=\"insufficient_scope\", scope=\"write\"".to_owned();
    for request in calls("save") {
        assert_eq!(send(&with_token("read write"), &request), (200, None, 1));
        let refused = (403, Some(missing.clone()), 0);
        for permissions in ["", "publish read"] {
            assert_eq!(send(&with_token(permissions), &request), refused);
        }
    }
}

#[test]
fn a_tool_with_no_answer_is_closed_for_every_token() {
    let missing = "Bearer error=\"insufficient_scope\"".to_owned();
    for request in calls("a_new_tool") {
        let sent = send(&with_token("publish read write"), &request);
        assert_eq!(sent, (403, Some(missing.clone()), 0), "{}", request.path);
    }
}

/// `caller` never gives this; a handler that took the token out does.
#[test]
fn without_its_token_an_allowed_caller_runs_no_tool() {
    let caller = Caller {
        admission: Admission::Allowed,
        token: None,
    };
    let missing = Some("Bearer error=\"insufficient_scope\"".to_owned());
    for request in calls("save") {
        assert_eq!(send(&caller, &request), (403, missing.clone(), 0));
    }
    for request in calls("look") {
        assert_eq!(send(&caller, &request), (200, None, 1));
    }
}

#[test]
fn a_public_tool_needs_no_permission_and_no_token() {
    let nobody = Caller {
        admission: Admission::Anonymous,
        token: None,
    };
    for request in calls("look") {
        assert_eq!(send(&with_token(""), &request), (200, None, 1));
        assert_eq!(send(&nobody, &request), (200, None, 1));
    }
    let realm = Some("Bearer realm=\"test\"".to_owned());
    for request in calls("save") {
        assert_eq!(send(&nobody, &request), (401, realm.clone(), 0));
    }
}

/// Review 31, N4: this answer is about the version, not about the permission.
#[test]
fn only_the_403_says_which_permission_is_missing() {
    let request = mcp("save").with_header("MCP-Protocol-Version", "1999-01-01");
    assert_eq!(send(&with_token("read"), &request), (400, None, 0));
}

#[test]
fn another_path_is_left_to_the_host() {
    let ran = Ran::default();
    let request = Request::new("GET", "https://app.example", "/about");
    let caller = with_token("");
    let answer = caller.answer(&REGISTRY, &request, &ran, &[], permission_of);
    assert!(answer.now_or_never().unwrap().is_none());
}
