//! The output of a tool is serialized once, by the tool, and embedded as it
//! is: A2A, MCP and REST carry the same bytes. A re-parse would change
//! `1.0`, an integer above `u64::MAX` or the order of the fields.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{
    Access, Admission, Context, Effects, Paths, Registry, Request, Rest, Service, TokenHelp, Tool,
    ToolDef, ToolError,
};
use common::{ORIGIN, block_on};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// No input.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoInput {}

/// Numbers that a re-parse would write in another way.
#[derive(Serialize, JsonSchema)]
pub struct Numbers {
    /// A float with no fraction.
    pub z: f64,
    /// An integer above `u64::MAX`.
    pub big: u128,
    /// After `big`, although `a` sorts first.
    pub a: i64,
}

/// The only tool.
pub struct GetNumbers;

impl Tool<()> for GetNumbers {
    const NAME: &'static str = "get_numbers";
    const TITLE: &'static str = "Get numbers";
    const DESCRIPTION: &'static str = "Numbers for the byte test.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::get("/api/v1/numbers", &[], &[]);
    const EFFECTS: Effects = Effects::READ;
    const TAGS: &'static [&'static str] = &["test"];
    const EXAMPLE: &'static str = "{}";
    type Input = NoInput;
    type Output = Numbers;
    async fn call(_: &(), _: NoInput) -> Result<Numbers, ToolError> {
        Ok(Numbers {
            z: 1.0,
            big: 1 << 70,
            a: -5,
        })
    }
}

static TOOLS: [ToolDef<()>; 1] = [ToolDef::of::<GetNumbers>()];
static NUMBERS: Registry<()> = Registry::new(
    Service {
        name: "numbers",
        title: "Numbers",
        version: "1.0.0",
        summary: "Numbers.",
        instructions: "Numbers.",
        provider: None,
        links: &[],
        token: TokenHelp {
            how: "None.",
            variable: "NUMBERS_TOKEN",
            challenge: "Bearer",
        },
        paths: Paths::DEFAULT,
    },
    &TOOLS,
);

const RAW: &str = r#"{"z":1.0,"big":1180591620717411303424,"a":-5}"#;

fn body(req: &Request) -> String {
    let cx = Context {
        backend: &(),
        admission: &Admission::Anonymous,
        allowed_origins: &[],
    };
    let answer = block_on(NUMBERS.handle(req, &cx)).unwrap();
    assert_eq!(answer.response.status, 200);
    String::from_utf8(answer.response.body).unwrap()
}

#[test]
fn a2a_mcp_and_rest_embed_the_same_bytes() {
    let rest = body(&Request::new("GET", ORIGIN, "/api/v1/numbers"));
    assert!(rest.contains(&format!(r#""data":{RAW}"#)), "{rest}");
    let mcp = body(&common::call("get_numbers", json!({})));
    assert!(
        mcp.contains(&format!(r#""structuredContent":{RAW}"#)),
        "{mcp}"
    );
    let a2a = body(&common::a2a::call("get_numbers", json!({})));
    assert!(
        a2a.contains(&format!(
            r#""parts":[{{"data":{RAW},"mediaType":"application/json"}}]"#
        )),
        "{a2a}"
    );
}
