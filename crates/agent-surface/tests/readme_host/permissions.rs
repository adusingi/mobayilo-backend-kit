//! The code of the section "Permissions" in the README of `api-tokens`,
//! compiled and run: the step between `caller` of step 4 and `handle`. It is
//! tested here, because this crate has the registry and the three ways to
//! call a tool. A test keeps the README block equal to the marked code.

use super::common::registry::{Catalog, Memory};
use super::common::{REGISTRY, a2a, block_on, call, json_request, legacy};
use super::{APP, Fake, Store, caller};
use api_tokens::{Permissions, TokenFormat};
use serde_json::json;

type Backend = dyn Catalog;

// README permissions: begin
use agent_surface::{Access, Admission, Answer, Context, Request};
use api_tokens::sql::ActiveToken;

/// The permission that each token tool needs. No answer: no token runs it.
fn permission_of(tool: &str) -> Option<&'static str> {
    match tool {
        "save_item" | "rename_item" => Some("write"),
        _ => None,
    }
}

/// `None`: the token has the permission `needed`. Else the value of
/// `WWW-Authenticate` that says what is missing (RFC 6750, section 3).
fn refusal(token: &ActiveToken, needed: Option<&str>) -> Option<String> {
    const MISSING: &str = "Bearer error=\"insufficient_scope\"";
    match needed {
        Some(name) if token.allows(name) => None,
        Some(name) => Some(format!("{MISSING}, scope=\"{name}\"")),
        None => Some(MISSING.to_owned()),
    }
}

/// Runs the request for the caller that `decide` gave (`agent-surface`,
/// step 4). `token` is `Some` only for an active token.
async fn answer(
    backend: &Backend,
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
        backend,
        admission: &admission,
        allowed_origins: &[],
    };
    let mut answer = REGISTRY.handle(request, &cx).await?;
    // Another mistake, like a wrong protocol version, can answer first.
    if let Some(challenge) = refused.filter(|_| answer.response.status == 403) {
        answer.response = answer.response.header("www-authenticate", challenge);
    }
    Some(answer)
}
// README permissions: end

/// The token of a request, and what the answer must never show.
struct Key {
    store: Store,
    format: TokenFormat,
    text: String,
}

fn key(names: &[&str]) -> Key {
    let format = TokenFormat::new("app_live_").unwrap();
    let store = Store::default();
    let token = format.generate().unwrap();
    let may = Permissions::new(names).unwrap();
    store.insert(APP, "person@example.com", &token, &may, false);
    Key {
        store,
        format,
        text: token.reveal().to_owned(),
    }
}

/// The whole host: the answer, and the number of items after it (3 before).
fn send(key: &Key, request: &Request, with_token: bool) -> (Answer, usize) {
    let bearer = format!("Bearer {}", key.text);
    let header = with_token.then_some(bearer.as_str());
    let counter = Fake::default();
    let found = caller(&counter, &key.store, &key.format, None, header, None);
    let (admission, token) = block_on(found).unwrap();
    let memory = Memory::new(5);
    let sent = block_on(answer(&memory, request, admission, token.as_ref())).unwrap();
    let items = memory.items.borrow().len();
    (sent, items)
}

/// `save_item`, a token tool, over REST, MCP and A2A.
fn save() -> [Request; 3] {
    let item = a2a::save_input();
    [
        json_request("POST", "/api/v1/items", &item),
        call("save_item", item.clone()),
        a2a::call("save_item", item),
    ]
}

fn challenge(answer: &Answer) -> Option<&str> {
    answer.response.header_value("www-authenticate")
}

#[test]
fn a_token_without_the_permission_runs_no_tool_and_hears_which_one_is_missing() {
    let missing = Some("Bearer error=\"insufficient_scope\", scope=\"write\"");
    for names in [&[][..], &["read"], &["publish", "read"]] {
        let key = key(names);
        for request in save() {
            let (answer, items) = send(&key, &request, true);
            let path = &request.path;
            assert_eq!(answer.response.status, 403, "{path} {names:?}");
            assert_eq!(challenge(&answer), missing, "{path} {names:?}");
            assert_eq!(items, 3, "{path} ran the tool");
            let body = String::from_utf8(answer.response.body).unwrap();
            let shown = format!("{:?} {body}", answer.response.headers);
            for secret in [&key.text[9..], &key.text[..13], "person@example.com"] {
                assert!(!shown.contains(secret), "{path}: {shown}");
            }
        }
    }
}

#[test]
fn a_token_with_the_permission_runs_the_tool() {
    let key = key(&["write"]);
    for request in save() {
        let (answer, items) = send(&key, &request, true);
        assert!(answer.response.status < 300, "{}", request.path);
        assert_eq!((challenge(&answer), items), (None, 4), "{}", request.path);
    }
}

#[test]
fn what_needs_no_token_stays_usable_with_any_token_and_with_none() {
    let key = key(&[]);
    let list = |v| call("list_tags", v);
    for request in [
        Request::new("GET", super::common::ORIGIN, "/api/v1/tags"),
        list(json!({})),
        a2a::call("list_tags", json!({})),
        legacy("tools/list", json!({})),
        Request::new("GET", super::common::ORIGIN, "/llms.txt"),
    ] {
        for with_token in [true, false] {
            let (answer, _) = send(&key, &request, with_token);
            assert_eq!(answer.response.status, 200, "{}", request.path);
            assert_eq!(challenge(&answer), None, "{}", request.path);
        }
    }
}

#[test]
fn a_caller_without_a_token_is_still_asked_for_one() {
    let key = key(&["write"]);
    for request in save() {
        let (answer, items) = send(&key, &request, false);
        assert_eq!((answer.response.status, items), (401, 3));
        let asked = Some(REGISTRY.service.token.challenge);
        assert_eq!(challenge(&answer), asked, "{}", request.path);
    }
}

/// Review 31, N4: this answer is about the version, not about the permission.
#[test]
fn only_the_403_says_which_permission_is_missing() {
    let request = call("save_item", a2a::save_input());
    let request = request.with_header("MCP-Protocol-Version", "1999-01-01");
    let (answer, items) = send(&key(&["read"]), &request, true);
    assert_eq!((answer.response.status, items), (400, 3));
    assert_eq!(challenge(&answer), None);
}

#[test]
fn a_tool_with_no_answer_is_refused_for_every_token() {
    assert_eq!(permission_of("a_new_tool"), None);
    let key = key(&["publish", "read", "write"]);
    let bearer = format!("Bearer {}", key.text);
    let counter = Fake::default();
    let found = caller(&counter, &key.store, &key.format, None, Some(&bearer), None);
    let token = block_on(found).unwrap().1.unwrap();
    let refused = refusal(&token, permission_of("a_new_tool"));
    assert_eq!(
        refused.as_deref(),
        Some("Bearer error=\"insufficient_scope\"")
    );
}

// README check: begin
#[test]
fn every_token_tool_has_a_permission() {
    for tool in REGISTRY.tools {
        let public = tool.access == Access::Public;
        assert!(
            public || permission_of(tool.name).is_some(),
            "{}",
            tool.name
        );
    }
}
// README check: end

#[test]
fn the_readme_of_api_tokens_shows_this_code() {
    let source = include_str!("permissions.rs");
    let readme = include_str!("../../../api-tokens/README.md");
    for name in ["permissions", "check"] {
        let begin = format!("// README {name}: begin\n");
        let start = source.find(&begin).unwrap() + begin.len();
        let stop = source.find(&format!("// README {name}: end\n")).unwrap();
        let code = format!("```rust\n{}```\n", &source[start..stop]);
        assert!(readme.contains(&code), "the block {name} differs");
    }
}
