//! Tools that are not as the others: inputs that a command cannot give, an
//! idempotent change, and a change that overwrites data.

use std::collections::BTreeMap;

use agent_surface::{
    Access, Effects, Method, Param, ParamKind, Registry, Rest, Tool, ToolDef, ToolError,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

/// A choice: each form has its own fields.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Target {
    Email { address: String },
    Link { url: String },
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExportInput {
    pub name: String,
    #[serde(flatten)]
    pub target: Target,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AnyInput {
    pub name: String,
    #[serde(flatten)]
    pub more: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NameInput {
    pub name: String,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub any: Option<Value>,
}

/// `owner` must be there, and it can be `null`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(extend("required" = ["name", "owner"]))]
pub struct OwnerInput {
    pub name: String,
    pub owner: Option<String>,
    #[serde(default)]
    pub tags: Vec<Option<String>>,
}

const STATE: Param = Param {
    name: "state",
    description: "The state",
    required: false,
    kind: ParamKind::Text,
    example: "open",
};
const NAME: Param = Param {
    name: "name",
    required: true,
    ..STATE
};
const SAME_AGAIN: Effects = Effects {
    idempotent: true,
    ..Effects::WRITE
};
const REPLACE: Effects = Effects {
    destructive: true,
    ..Effects::WRITE
};

macro_rules! tool {
    ($ty:ident, $name:literal, $effects:expr, $rest:expr, $example:literal, $input:ty) => {
        tool!($ty, $name, $effects, $rest, $example, $input, Access::Token);
    };
    ($ty:ident, $name:literal, $effects:expr, $rest:expr, $example:literal, $input:ty, $access:expr) => {
        pub struct $ty;
        impl Tool<()> for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $name;
            const DESCRIPTION: &'static str = "A tool for a test.";
            const ACCESS: Access = $access;
            const REST: Rest = $rest;
            const EFFECTS: Effects = $effects;
            const TAGS: &'static [&'static str] = &["odd"];
            const EXAMPLE: &'static str = $example;
            type Input = $input;
            type Output = Value;
            async fn call((): &(), _: $input) -> Result<Value, ToolError> {
                Ok(Value::Null)
            }
        }
    };
}

const fn post(path: &'static str) -> Rest {
    Rest::body(Method::Post, path, &[])
}

tool!(
    Export,
    "export_note",
    Effects::WRITE,
    post("/api/v1/export"),
    r#"{"name":"x","kind":"email","address":"a@example.com"}"#,
    ExportInput
);
tool!(
    Label,
    "label_note",
    Effects::WRITE,
    post("/api/v1/label"),
    r#"{"name":"x"}"#,
    AnyInput
);
tool!(
    Seek,
    "seek_note",
    Effects::READ,
    Rest::get("/api/v1/seek", &[], &[NAME, STATE]),
    r#"{"name":"x"}"#,
    NameInput
);
tool!(
    Set,
    "set_note",
    SAME_AGAIN,
    post("/api/v1/set"),
    r#"{"name":"x"}"#,
    NameInput
);
tool!(
    Replace,
    "replace_note",
    REPLACE,
    post("/api/v1/replace"),
    r#"{"name":"x"}"#,
    NameInput
);
tool!(
    Give,
    "give_note",
    Effects::WRITE,
    post("/api/v1/give"),
    r#"{"name":"x","owner":"Ana"}"#,
    OwnerInput
);
tool!(
    Wipe,
    "wipe_note",
    REPLACE,
    post("/api/v1/wipe"),
    r#"{"name":"x"}"#,
    NameInput,
    Access::Public
);

static TOOLS: [ToolDef<()>; 7] = [
    ToolDef::of::<Export>(),
    ToolDef::of::<Label>(),
    ToolDef::of::<Seek>(),
    ToolDef::of::<Set>(),
    ToolDef::of::<Replace>(),
    ToolDef::of::<Give>(),
    ToolDef::of::<Wipe>(),
];

pub static REGISTRY: Registry<()> = Registry::new(super::notes::REGISTRY.service, &TOOLS);
