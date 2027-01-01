//! A registry with what the neutral one does not have: each kind of field,
//! pages, a tool that removes data, and answers with dangerous text.

use std::collections::BTreeMap;

use agent_surface::{
    Access, Effects, Link, Method, Param, ParamKind, Paths, Registry, Rest, Service, TokenHelp,
    Tool, ToolDef, ToolError,
};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// The backend: the cursor that every page sends.
pub struct Board(pub String);

/// The state of a note.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Open,
    Done,
}

/// How important a note is.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// It can wait.
    #[default]
    Low,
    /// Do it today.
    High,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// The number of notes.
    #[serde(default = "twenty")]
    pub limit: u32,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub state: Option<State>,
    #[serde(default)]
    pub query: Option<String>,
}

fn twenty() -> u32 {
    20
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindInput {
    pub q: String,
    #[serde(default)]
    pub offset: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Owner {
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Note {
    pub title: String,
    pub id: u64,
    pub link: String,
    pub owner: Owner,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Page {
    pub notes: Vec<Note>,
    pub next_cursor: Option<String>,
    pub total: u32,
}

/// Every kind of field.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriteInput {
    /// The title. Read it back with get_note
    pub title: String,
    #[serde(default)]
    pub level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    #[serde(default)]
    pub pinned: bool,
    pub tags: Vec<String>,
    #[serde(default)]
    pub pages: Vec<i32>,
    #[serde(default)]
    pub states: Vec<State>,
    #[serde(default)]
    pub more: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub id: u64,
    /// The text. `null` removes it.
    #[serde(default, deserialize_with = "given")]
    #[schemars(with = "Option<String>")]
    pub text: Option<Option<String>>,
}

/// `null` and "not there" are two things.
fn given<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Updated {
    pub id: u64,
    pub change: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct IdInput {
    pub id: u64,
}

const fn param(name: &'static str, kind: ParamKind, required: bool) -> Param {
    Param {
        name,
        description: "A field. See list_notes",
        required,
        kind,
        example: "1",
    }
}
const ID: &[Param] = &[param("id", ParamKind::Integer, true)];
const REMOVE: Effects = Effects {
    destructive: true,
    ..Effects::WRITE
};

macro_rules! tool {
    ($ty:ident, $name:literal, $title:literal, $access:ident, $effects:expr, $rest:expr,
     $example:literal, $input:ty => $output:ty, |$b:ident, $i:ident| $body:expr) => {
        pub struct $ty;
        impl Tool<Board> for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $title;
            const DESCRIPTION: &'static str = concat!($title, ". See also get_note.");
            const ACCESS: Access = Access::$access;
            const REST: Rest = $rest;
            const EFFECTS: Effects = $effects;
            const TAGS: &'static [&'static str] = &["notes"];
            const EXAMPLE: &'static str = $example;
            type Input = $input;
            type Output = $output;
            async fn call($b: &Board, $i: $input) -> Result<$output, ToolError> {
                $body
            }
        }
    };
}

fn note(id: u64) -> Note {
    Note {
        title: format!("Note {id}\u{1b}[31m\nof a \u{202e}person"),
        id,
        link: format!("https://files.example.com/a-very-long-path-of-a-note/{id}"),
        owner: Owner { name: "Ana".into() },
    }
}

tool!(ListNotes, "list_notes", "List notes", Public, Effects::READ,
Rest::get("/api/v1/notes", &[], &[
    param("limit", ParamKind::Integer, false),
    param("cursor", ParamKind::Text, false),
    param("state", ParamKind::Text, false),
    param("query", ParamKind::Text, false),
]), r#"{"state":"open"}"#,
ListInput => Page, |b, i| {
    let _ = (i.limit, i.state, i.query);
    let last = i.cursor.is_some_and(|cursor| cursor == b.0);
    let next_cursor = (!last).then(|| b.0.clone());
    Ok(Page { notes: vec![note(1), note(2)], next_cursor, total: 4 })
});
tool!(FindNotes, "find_notes", "Find notes", Public, Effects::READ,
Rest::get("/api/v1/find", &[], &[
    param("q", ParamKind::Text, true),
    param("offset", ParamKind::Integer, false),
]), r#"{"q":"castle"}"#,
FindInput => Page, |_b, i| {
    let most = if i.q == "gone" { 0 } else { 2 };
    let notes = (i.offset..3).take(most).map(|id| note(id.into())).collect();
    Ok(Page { notes, next_cursor: None, total: 3 })
});
tool!(GetNote, "get_note", "Get a note", Public, Effects::READ,
Rest::get("/api/v1/notes/{id}", ID, &[]), r#"{"id":1}"#,
IdInput => BTreeMap<String, String>, |_b, i| match i.id {
    500 => Err(ToolError::internal()),
    409 => Err(ToolError::conflict("Two\u{1b}[2J notes")),
    _ => Ok(BTreeMap::from([("k\u{1b}]0;x\u{7}ey\nz".into(), "v\u{9b}1\nw".into())])),
});
tool!(WriteNote, "write_note", "Write a note", Token, Effects::WRITE,
Rest::body(Method::Post, "/api/v1/notes", &[]), r#"{"title":"A castle","tags":["stone"]}"#,
WriteInput => WriteInput, |_b, i| Ok(i));
tool!(UpdateNote, "update_note", "Change a note", Token, Effects::WRITE,
Rest::body(Method::Patch, "/api/v1/notes/{id}", ID), r#"{"id":1,"text":"It is old"}"#,
UpdateInput => Updated, |_b, i| {
    Ok(Updated { id: i.id, change: format!("{:?}", i.text) })
});
tool!(DeleteNote, "delete_note", "Delete a note", Token, REMOVE,
Rest { method: Method::Delete, ..Rest::get("/api/v1/notes/{id}", ID, &[]) }, r#"{"id":1}"#,
IdInput => (), |_b, i| {
    let _ = i.id;
    Ok(())
});

pub static TOOLS: [ToolDef<Board>; 6] = [
    ToolDef::of::<ListNotes>(),
    ToolDef::of::<FindNotes>(),
    ToolDef::of::<GetNote>(),
    ToolDef::of::<WriteNote>(),
    ToolDef::of::<UpdateNote>(),
    ToolDef::of::<DeleteNote>(),
];

pub static REGISTRY: Registry<Board> = Registry::new(
    Service {
        name: "notes",
        title: "Notes",
        version: "1.0.0",
        summary: "Notes.",
        instructions: "Notes.",
        provider: None::<Link>,
        links: &[],
        token: TokenHelp {
            how: "Make one at /settings/tokens.",
            variable: "FILES_TOKEN",
            challenge: "Bearer",
        },
        paths: Paths::DEFAULT,
    },
    &TOOLS,
);
