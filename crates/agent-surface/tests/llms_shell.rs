//! Review 19b L1 and L2: every command line of `llms.txt` is safe shell. A
//! real `sh` runs each line with `printf` in place of the program, so the
//! test sees the words that the program would get.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::rest::{Route, route};
use agent_surface::{
    Access, Effects, Method, Param, ParamKind, Registry, Rest, Tool, ToolDef, ToolError,
};
use common::REGISTRY;
use common::registry::Catalog;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::process::Command;

type B = dyn Catalog;

const NASTY: &str = "it's $(echo INJECTED) 'x";

/// Input and output of the two tools.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Text {
    /// The text.
    pub title: String,
}

const TITLE: Param = Param {
    name: "title",
    description: "A title.",
    required: true,
    kind: ParamKind::Text,
    example: "x",
};

macro_rules! echo_tool {
    ($ty:ident, $name:literal, $rest:expr, $example:expr) => {
        pub struct $ty;
        impl Tool<B> for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = "Echo";
            const DESCRIPTION: &'static str = "Echo the title.";
            const ACCESS: Access = Access::Public;
            const REST: Rest = $rest;
            const EFFECTS: Effects = Effects::READ;
            const TAGS: &'static [&'static str] = &["echo"];
            const EXAMPLE: &'static str = $example;
            type Input = Text;
            type Output = Text;
            async fn call(_: &B, input: Text) -> Result<Text, ToolError> {
                Ok(input)
            }
        }
    };
}

echo_tool!(
    ByPath,
    "by_path",
    Rest::get("/api/v1/titles/{title}", &[TITLE], &[]),
    r#"{"title":"it's $(echo INJECTED) 'x"}"#
);
echo_tool!(
    ByBody,
    "by_body",
    Rest::body(Method::Post, "/api/v1/titles", &[]),
    r#"{"title":"it's $(echo INJECTED) 'x"}"#
);

static TOOLS: [ToolDef<B>; 2] = [ToolDef::of::<ByPath>(), ToolDef::of::<ByBody>()];
static ECHO: Registry<B> = Registry::new(REGISTRY.service, &TOOLS);

/// The words that `sh` gives to `program` on `line`, with `printf` in its
/// place. `CATALOG_TOKEN` is set to `tok`.
fn words(line: &str, program: &str) -> Vec<String> {
    let rest = line.strip_prefix(program).expect(line);
    let script = format!("printf '%s\\n' {rest}");
    let out = Command::new("sh")
        .arg("-c")
        .arg(&script)
        .env("CATALOG_TOKEN", "tok")
        .output()
        .unwrap();
    assert!(out.status.success(), "{script}: {out:?}");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn curl_lines(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with("curl ")).collect()
}

#[test]
fn curl_lines_quote_every_word_and_encode_path_values() {
    let text = ECHO.llms_txt("https://x.test");
    let lines = curl_lines(&text);
    assert_eq!(lines.len(), 3, "{text}");
    // The A2A example comes first, before the tools.
    let a2a = words(lines[0], "curl");
    assert_eq!(
        a2a[..7],
        [
            "-s",
            "https://x.test/a2a",
            "-H",
            "A2A-Version: 1.0",
            "-H",
            "content-type: application/json",
            "-d"
        ]
    );
    let body: serde_json::Value = serde_json::from_str(&a2a[7]).unwrap();
    let data = &body["params"]["message"]["parts"][0]["data"];
    assert_eq!(
        (&data["skill"], &data["input"]["title"]),
        (&serde_json::json!("by_path"), &serde_json::json!(NASTY))
    );
    let get = words(lines[1], "curl");
    assert_eq!(get[0], "-s");
    let path = get[1].strip_prefix("https://x.test").unwrap();
    assert!(!path.contains(' ') && !path.contains('\''), "{path}");
    let Route::Tool(tool, params) = route(&TOOLS, "GET", path) else {
        panic!("{path} reaches no tool")
    };
    assert_eq!((tool.name, params[0].1.as_str()), ("by_path", NASTY));
    let post = words(lines[2], "curl");
    let body = serde_json::json!({ "title": NASTY }).to_string();
    assert_eq!(
        post,
        [
            "-s",
            "-X",
            "POST",
            "https://x.test/api/v1/titles",
            "-H",
            "content-type: application/json",
            "-d",
            body.as_str()
        ]
    );
}

#[test]
fn the_token_header_still_reads_the_variable() {
    let text = REGISTRY.llms_txt("https://catalog.test");
    let rename = curl_lines(&text)
        .into_iter()
        .find(|l| l.contains("-X PATCH"))
        .unwrap();
    let got = words(rename, "curl");
    assert!(
        got.contains(&"Authorization: Bearer tok".to_owned()),
        "{got:?}"
    );
    assert!(got.contains(&"https://catalog.test/api/v1/items/1".to_owned()));
}

#[test]
fn the_claude_mcp_add_line_quotes_the_origin() {
    let origin = "http://a$(touch${IFS}pwned)'x.example";
    let text = REGISTRY.llms_txt(origin);
    let start = text.find("`claude mcp add").unwrap() + 1;
    let line = &text[start..start + text[start..].find('`').unwrap()];
    assert_eq!(
        words(line, "claude mcp add"),
        ["--transport", "http", "catalog", &format!("{origin}/mcp")]
    );
}
