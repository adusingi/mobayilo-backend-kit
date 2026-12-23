//! A protobuf client sends every number of a data part as a double: the A2A
//! input reads an integral double below 2^53 as the exact integer that the
//! client wrote, and refuses a larger one in an integer field.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{
    Access, Admission, Context, Effects, Method, Paths, Registry, Rest, Service, TokenHelp, Tool,
    ToolDef, ToolError,
};
use common::block_on;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An integer.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Id {
    /// Any integer.
    pub id: i64,
}

/// A ratio.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ratio {
    /// Any number.
    pub r: f64,
}

/// Gives the integer back.
pub struct EchoId;

impl Tool<()> for EchoId {
    const NAME: &'static str = "echo_id";
    const TITLE: &'static str = "Echo an id";
    const DESCRIPTION: &'static str = "Gives the integer back.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::body(Method::Post, "/api/v1/echo", &[]);
    const EFFECTS: Effects = Effects::READ;
    const TAGS: &'static [&'static str] = &["test"];
    const EXAMPLE: &'static str = r#"{"id":1}"#;
    type Input = Id;
    type Output = Id;
    async fn call(_: &(), input: Id) -> Result<Id, ToolError> {
        Ok(input)
    }
}

/// Gives the ratio back; its example holds a whole float.
pub struct EchoRatio;

impl Tool<()> for EchoRatio {
    const NAME: &'static str = "echo_ratio";
    const TITLE: &'static str = "Echo a ratio";
    const DESCRIPTION: &'static str = "Gives the ratio back.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::body(Method::Post, "/api/v1/ratio", &[]);
    const EFFECTS: Effects = Effects::READ;
    const TAGS: &'static [&'static str] = &["test"];
    const EXAMPLE: &'static str = r#"{"r":1.0}"#;
    type Input = Ratio;
    type Output = Ratio;
    async fn call(_: &(), input: Ratio) -> Result<Ratio, ToolError> {
        Ok(input)
    }
}

static TOOLS: [ToolDef<()>; 2] = [ToolDef::of::<EchoId>(), ToolDef::of::<EchoRatio>()];
static DOUBLES: Registry<()> = Registry::new(
    Service {
        name: "doubles",
        title: "Doubles",
        version: "1.0.0",
        summary: "Doubles.",
        instructions: "Doubles.",
        provider: None,
        links: &[],
        token: TokenHelp {
            how: "None.",
            variable: "DOUBLES_TOKEN",
            challenge: "Bearer",
        },
        paths: Paths::DEFAULT,
    },
    &TOOLS,
);

/// The answer of a `SendMessage` that calls `echo_id` with the raw JSON
/// number `number` (written as the client wrote it).
fn echo(number: &str) -> Value {
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"SendMessage","params":{{"message":{{"messageId":"m","role":"ROLE_USER","parts":[{{"data":{{"skill":"echo_id","input":{{"id":{number}}}}}}}]}}}}}}"#
    );
    let req = common::a2a::raw(&body).with_header("A2A-Version", "1.0");
    let cx = Context {
        backend: &(),
        admission: &Admission::Anonymous,
        allowed_origins: &[],
    };
    let answer = block_on(DOUBLES.handle(&req, &cx)).unwrap();
    serde_json::from_slice(&answer.response.body).unwrap()
}

/// The integer that the tool got, or the JSON-RPC error code.
fn got(number: &str) -> Result<i64, Value> {
    let v = echo(number);
    let artifact = &v["result"]["task"]["artifacts"][0]["parts"][0]["data"]["id"];
    artifact.as_i64().ok_or_else(|| v["error"]["code"].clone())
}

#[test]
fn the_largest_exact_doubles_reach_the_tool_as_the_same_integer() {
    for n in [
        9_007_199_254_740_991_i64,
        4_503_599_627_370_497,
        1_801_503_814_106_415,
    ] {
        for n in [n, -n] {
            assert_eq!(got(&format!("{n}.0")), Ok(n), "{n}.0");
        }
    }
}

#[test]
fn many_integral_doubles_below_2_pow_53_reach_the_tool_unchanged() {
    // xorshift64 with a fixed seed: the same numbers on every run.
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    for _ in 0..4000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let n = i64::try_from(state >> 11).unwrap();
        let n = if state & 1 == 0 { n } else { -n };
        assert_eq!(got(&format!("{n}.0")), Ok(n), "{n}.0");
    }
}

#[test]
fn a_double_from_2_pow_53_is_refused_by_an_integer_field() {
    for number in [
        "9007199254740992.0",
        "-9007199254740992.0",
        "9007199254740993.0",
        "1e16",
        "2.5",
    ] {
        assert_eq!(got(number), Err(Value::from(-32602)), "{number}");
    }
}

#[test]
fn testkit_accepts_a_whole_float_in_an_example() {
    assert_eq!(agent_surface::testkit::check(&DOUBLES), Ok(()));
}
