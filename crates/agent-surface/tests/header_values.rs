//! Review 19b L3: no header value of an answer holds a control character,
//! whatever text the host gives (a challenge built from token data, a
//! `TokenHelp` value).
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{Admission, Context, Registry, Response, TokenHelp};
use common::registry::{Catalog, Memory, TOOLS};
use common::{Host, REGISTRY, block_on, call, json_request};
use serde_json::json;

const SPLIT: &str = "Bearer\r\nSet-Cookie: a=b\u{0}\u{7f}\u{85}\t";
const CLEAN: &str = "BearerSet-Cookie: a=b";

fn clean(res: &Response) {
    for (name, value) in &res.headers {
        assert!(!value.chars().any(char::is_control), "{name}: {value:?}");
    }
}

#[test]
fn a_host_challenge_loses_its_control_characters() {
    let host = Host::refused(Admission::Unauthorized {
        challenge: SPLIT.into(),
    });
    for answer in [
        host.call("GET", "/api/v1/tags"),
        host.send(&call("list_tags", json!({}))),
    ] {
        let res = &answer.response;
        assert_eq!(res.status, 401);
        assert_eq!(res.header_value("www-authenticate"), Some(CLEAN));
        clean(res);
    }
}

static SPLIT_REGISTRY: Registry<dyn Catalog> = Registry::new(
    agent_surface::Service {
        token: TokenHelp {
            challenge: SPLIT,
            ..REGISTRY.service.token
        },
        ..REGISTRY.service
    },
    &TOOLS,
);

#[test]
fn a_token_help_challenge_loses_its_control_characters() {
    let memory = Memory::new(5);
    let backend: &dyn Catalog = &memory;
    let cx = Context {
        backend,
        admission: &Admission::Anonymous,
        allowed_origins: &[],
    };
    let rest = json_request("POST", "/api/v1/items", &json!({}));
    let mcp = call("save_item", json!({}));
    for req in [rest, mcp] {
        let res = block_on(SPLIT_REGISTRY.handle(&req, &cx)).unwrap().response;
        assert_eq!(res.status, 401);
        assert_eq!(res.header_value("www-authenticate"), Some(CLEAN));
        clean(&res);
    }
}

#[test]
fn every_value_set_through_the_builder_is_clean() {
    let res = Response::empty(200).header("x-test", "a\r\nb\u{1b}[31mc");
    assert_eq!(res.header_value("x-test"), Some("ab[31mc"));
}
