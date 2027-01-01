//! The registry with one public tool and two token tools, and their backend
//! on D1 with statements of the product itself.

use agent_surface::{
    Access, Effects, Method, Paths, Registry, Rest, Service, TokenHelp, Tool, ToolDef, ToolError,
};
use api_tokens::sql::ActiveToken;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use worker::D1Database;
use worker_host::Error;
use worker_host::d1::{self, Param, Statement};

/// The notes, for one caller.
pub struct Notes {
    db: D1Database,
    principal: Option<String>,
    target: RefCell<Option<String>>,
}

impl Notes {
    /// The backend of one request; `token` says who saves a note.
    pub fn new(db: D1Database, token: Option<&ActiveToken>) -> Self {
        let principal = token.map(|token| token.principal().to_owned());
        let target = RefCell::default();
        Self {
            db,
            principal,
            target,
        }
    }

    /// The note that the tool of this request saved or published.
    pub fn target(&self) -> Option<String> {
        self.target.borrow().clone()
    }
}

/// A statement of this Worker.
pub struct Own<'a>(pub &'static str, pub Vec<Param<'a>>);

impl Statement for Own<'_> {
    fn sql(&self) -> &'static str {
        self.0
    }
    fn params(&self) -> Vec<Param<'_>> {
        self.1.clone()
    }
}

/// A note.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Note {
    /// The number of the note.
    pub id: i64,
    /// The text.
    pub text: String,
}

/// The newest public notes.
#[derive(Serialize, JsonSchema)]
pub struct NoteList {
    /// At most 20 notes, newest first.
    pub notes: Vec<Note>,
}

/// No input.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoInput {}

/// The input of `save_note`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewNote {
    /// The text of the note.
    pub text: String,
}

fn failed(step: Error) -> ToolError {
    worker::console_error!("notes: {step}");
    ToolError::internal()
}

/// `list_notes`.
pub struct ListNotes;

impl Tool<Notes> for ListNotes {
    const NAME: &'static str = "list_notes";
    const TITLE: &'static str = "List notes";
    const DESCRIPTION: &'static str = "List the newest public notes, at most 20.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::get("/api/v1/notes", &[], &[]);
    const EFFECTS: Effects = Effects::READ;
    const TAGS: &'static [&'static str] = &["notes"];
    const EXAMPLE: &'static str = "{}";
    type Input = NoInput;
    type Output = NoteList;
    async fn call(backend: &Notes, _input: NoInput) -> Result<NoteList, ToolError> {
        let newest = Own(
            "SELECT id, text FROM notes WHERE public = 1 ORDER BY id DESC LIMIT ?1",
            vec![Param::Integer(20)],
        );
        let notes = d1::rows(&backend.db, &newest).await.map_err(failed)?;
        Ok(NoteList { notes })
    }
}

/// `save_note`.
pub struct SaveNote;

impl Tool<Notes> for SaveNote {
    const NAME: &'static str = "save_note";
    const TITLE: &'static str = "Save a note";
    const DESCRIPTION: &'static str = "Save a new note for the owner of the token.";
    const ACCESS: Access = Access::Token;
    const REST: Rest = Rest::body(Method::Post, "/api/v1/notes", &[]);
    const EFFECTS: Effects = Effects::WRITE;
    const TAGS: &'static [&'static str] = &["notes"];
    const EXAMPLE: &'static str = r#"{"text":"Buy a saw"}"#;
    type Input = NewNote;
    type Output = Note;
    async fn call(backend: &Notes, input: NewNote) -> Result<Note, ToolError> {
        let principal = backend.principal.as_deref().unwrap_or_default();
        let insert = Own(
            "INSERT INTO notes (principal, text) VALUES (?1, ?2) RETURNING id, text",
            vec![Param::Text(principal), Param::Text(&input.text)],
        );
        let saved = d1::one::<Note>(&backend.db, &insert).await;
        let saved = saved.map_err(failed)?.ok_or_else(ToolError::internal)?;
        backend.target.replace(Some(format!("note:{}", saved.id)));
        Ok(saved)
    }
}

/// The input of `publish_note`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteId {
    /// The number of the note.
    pub id: i64,
}

/// `publish_note`.
pub struct PublishNote;

impl Tool<Notes> for PublishNote {
    const NAME: &'static str = "publish_note";
    const TITLE: &'static str = "Publish a note";
    const DESCRIPTION: &'static str = "Show a note of the owner of the token to everybody.";
    const ACCESS: Access = Access::Token;
    const REST: Rest = Rest::body(Method::Post, "/api/v1/notes/publish", &[]);
    const EFFECTS: Effects = Effects::WRITE;
    const TAGS: &'static [&'static str] = &["notes"];
    const EXAMPLE: &'static str = r#"{"id":1}"#;
    type Input = NoteId;
    type Output = Note;
    async fn call(backend: &Notes, input: NoteId) -> Result<Note, ToolError> {
        let principal = backend.principal.as_deref().unwrap_or_default();
        let publish = Own(
            "UPDATE notes SET public = 1 WHERE id = ?1 AND principal = ?2 RETURNING id, text",
            vec![Param::Integer(input.id), Param::Text(principal)],
        );
        let note = d1::one::<Note>(&backend.db, &publish).await;
        let note = note.map_err(failed)?;
        let note = note.ok_or_else(|| ToolError::not_found("There is no such note."))?;
        backend.target.replace(Some(format!("note:{}", note.id)));
        Ok(note)
    }
}

static TOOLS: [ToolDef<Notes>; 3] = [
    ToolDef::of::<ListNotes>(),
    ToolDef::of::<SaveNote>(),
    ToolDef::of::<PublishNote>(),
];

/// The tools of this Worker.
pub static REGISTRY: Registry<Notes> = Registry::new(
    Service {
        name: "notes",
        title: "Notes",
        version: "1.0.0",
        summary: "Notes for agents.",
        instructions: "list_notes is public; save_note and publish_note need a token that may do it.",
        provider: None,
        links: &[],
        token: TokenHelp {
            how: "The test makes the tokens.",
            variable: "NOTES_TOKEN",
            challenge: "Bearer realm=\"notes\"",
        },
        paths: Paths::DEFAULT,
    },
    &TOOLS,
);
