//! The [`Tool`] trait and its type-erased form, [`ToolDef`].

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::binding::{Access, Effects, Rest};
use crate::error::ToolError;
use crate::schema::root_schema;
use crate::text::cut;

/// A tool call in progress: a boxed, single-threaded future (a Worker runs on
/// one thread) of the output JSON, serialized once in struct field order.
pub type ToolFuture<'a> = Pin<Box<dyn Future<Output = Result<Box<RawValue>, ToolError>> + 'a>>;

/// One agent-facing tool, defined once.
///
/// `B` is the backend of the product, usually a `dyn` trait of the product
/// with one method per tool. Input and output are serde types with
/// `schemars` schemas; their doc comments are the field descriptions that
/// every interface shows to agents.
pub trait Tool<B: ?Sized> {
    /// Snake-case name, for example `list_items`.
    const NAME: &'static str;
    /// Short human title.
    const TITLE: &'static str;
    /// What the tool does and when to use it, written for an agent.
    const DESCRIPTION: &'static str;
    /// Who may call it.
    const ACCESS: Access;
    /// How the REST API exposes it.
    const REST: Rest;
    /// What a call does to the world.
    const EFFECTS: Effects;
    /// Keywords (UTCP tags, A2A skill tags). The first one is the OpenAPI tag.
    const TAGS: &'static [&'static str];
    /// A valid input, as JSON. `testkit::check` parses it as [`Tool::Input`].
    const EXAMPLE: &'static str;
    /// The arguments.
    type Input: DeserializeOwned + JsonSchema;
    /// The result.
    type Output: Serialize + JsonSchema;

    /// Run the tool on parsed input.
    fn call(
        backend: &B,
        input: Self::Input,
    ) -> impl Future<Output = Result<Self::Output, ToolError>>;
}

/// A tool with its types erased, so that every tool fits in one list.
pub struct ToolDef<B: ?Sized> {
    /// See [`Tool::NAME`].
    pub name: &'static str,
    /// See [`Tool::TITLE`].
    pub title: &'static str,
    /// See [`Tool::DESCRIPTION`].
    pub description: &'static str,
    /// See [`Tool::ACCESS`].
    pub access: Access,
    /// See [`Tool::REST`].
    pub rest: Rest,
    /// See [`Tool::EFFECTS`].
    pub effects: Effects,
    /// See [`Tool::TAGS`].
    pub tags: &'static [&'static str],
    /// See [`Tool::EXAMPLE`].
    pub example: &'static str,
    input: fn(&mut SchemaGenerator) -> Schema,
    output: fn(&mut SchemaGenerator) -> Schema,
    input_root: fn() -> Schema,
    output_root: fn() -> Schema,
    #[cfg(feature = "testkit")]
    parse: fn(Value) -> Result<(), String>,
    run: for<'a> fn(&'a B, Value) -> RunFuture<'a>,
}

/// A run of a tool that tells input that does not fit the tool
/// ([`Failed::Input`]) from an error of the tool ([`Failed::Tool`]).
pub(crate) type RunFuture<'a> = Pin<Box<dyn Future<Output = Result<Box<RawValue>, Failed>> + 'a>>;

/// Why a run failed.
#[derive(Debug)]
pub(crate) enum Failed {
    /// The input does not parse as the input type (400 `invalid_request`).
    Input(ToolError),
    /// The tool returned this error.
    Tool(ToolError),
}

impl Failed {
    /// The error, whatever its source.
    pub(crate) fn into_error(self) -> ToolError {
        match self {
            Self::Input(err) | Self::Tool(err) => err,
        }
    }
}

impl<B: ?Sized> ToolDef<B> {
    /// Erase tool `T`.
    #[must_use]
    pub const fn of<T: Tool<B>>() -> Self {
        Self {
            name: T::NAME,
            title: T::TITLE,
            description: T::DESCRIPTION,
            access: T::ACCESS,
            rest: T::REST,
            effects: T::EFFECTS,
            tags: T::TAGS,
            example: T::EXAMPLE,
            input: SchemaGenerator::subschema_for::<T::Input>,
            output: SchemaGenerator::subschema_for::<T::Output>,
            input_root: root_schema::<T::Input>,
            output_root: root_schema::<T::Output>,
            #[cfg(feature = "testkit")]
            parse: parse_erased::<B, T>,
            run: run_erased::<B, T>,
        }
    }

    /// The input schema, self-contained (JSON Schema 2020-12, `$defs` inside).
    #[must_use]
    pub fn input_schema(&self) -> Schema {
        (self.input_root)()
    }

    /// The output schema, self-contained.
    #[must_use]
    pub fn output_schema(&self) -> Schema {
        (self.output_root)()
    }

    /// The input schema from a shared generator (OpenAPI components).
    pub(crate) fn input_schema_in(&self, generator: &mut SchemaGenerator) -> Schema {
        (self.input)(generator)
    }

    /// The output schema from a shared generator.
    pub(crate) fn output_schema_in(&self, generator: &mut SchemaGenerator) -> Schema {
        (self.output)(generator)
    }

    /// [`ToolDef::example`] as JSON (`null` when it is not JSON).
    #[must_use]
    pub fn example_input(&self) -> Value {
        serde_json::from_str(self.example).unwrap_or(Value::Null)
    }

    /// Parse `input` as the input type, without a call.
    #[cfg(feature = "testkit")]
    pub(crate) fn parse(&self, input: Value) -> Result<(), String> {
        (self.parse)(input)
    }

    /// Parse `input` as the tool's input type and run it on `backend`.
    ///
    /// # Errors
    /// 400 `invalid_request` when `input` does not match the input type;
    /// otherwise what the backend returns.
    pub fn call<'a>(&self, backend: &'a B, input: Value) -> ToolFuture<'a> {
        let run = self.run(backend, input);
        Box::pin(async move { run.await.map_err(Failed::into_error) })
    }

    /// Parse `input` as the tool's input type and run it on `backend`, and
    /// say whether a failure is the input or the tool. A2A answers them in
    /// two ways.
    pub(crate) fn run<'a>(&self, backend: &'a B, input: Value) -> RunFuture<'a> {
        (self.run)(backend, input)
    }
}

impl<B: ?Sized> Clone for ToolDef<B> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<B: ?Sized> Copy for ToolDef<B> {}

impl<B: ?Sized> fmt::Debug for ToolDef<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ToolDef")
            .field("name", &self.name)
            .field("access", &self.access)
            .field("rest", &self.rest)
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "testkit")]
fn parse_erased<B: ?Sized, T: Tool<B>>(input: Value) -> Result<(), String> {
    serde_json::from_value::<T::Input>(input)
        .map(drop)
        .map_err(|e| e.to_string())
}

fn run_erased<B: ?Sized, T: Tool<B>>(backend: &B, input: Value) -> RunFuture<'_> {
    Box::pin(async move {
        let input: T::Input = serde_json::from_value(input).map_err(|e| {
            Failed::Input(ToolError::invalid(format!(
                "Invalid input: {}",
                cut(&e.to_string())
            )))
        })?;
        let output = T::call(backend, input).await.map_err(Failed::Tool)?;
        serde_json::value::to_raw_value(&output).map_err(|_| Failed::Tool(ToolError::internal()))
    })
}
