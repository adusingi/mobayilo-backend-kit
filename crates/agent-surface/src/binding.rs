//! The plain data of a tool besides its types: who may call it, what it does
//! to the world, and how the REST API exposes it.

/// Who may call a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Anyone, with or without a credential.
    Public,
    /// Only a caller whose credential the host accepted
    /// ([`Admission::Allowed`](crate::Admission::Allowed)).
    Token,
}

impl Access {
    /// `public` or `token`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Token => "token",
        }
    }
}

/// What a call does to the world: the MCP tool annotation hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    /// Changes nothing (MCP `readOnlyHint`).
    pub read_only: bool,
    /// May remove or overwrite data (MCP `destructiveHint`).
    pub destructive: bool,
    /// Repeating the same call changes nothing more (MCP `idempotentHint`).
    pub idempotent: bool,
    /// Reaches services outside this one (MCP `openWorldHint`).
    pub open_world: bool,
}

impl Effects {
    /// A read of stored data.
    pub const READ: Self = Self {
        read_only: true,
        destructive: false,
        idempotent: true,
        open_world: false,
    };
    /// A read that asks a service outside this one.
    pub const LOOKUP: Self = Self {
        open_world: true,
        ..Self::READ
    };
    /// A write that adds or changes one record.
    pub const WRITE: Self = Self {
        read_only: false,
        destructive: false,
        idempotent: false,
        open_world: false,
    };
}

/// HTTP methods of REST bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GET`
    Get,
    /// `POST`
    Post,
    /// `PUT`
    Put,
    /// `PATCH`
    Patch,
    /// `DELETE`
    Delete,
}

impl Method {
    /// The method name, in capitals.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// The JSON type that a path or query parameter becomes in the tool input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// A string, as sent.
    Text,
    /// A non-negative integer; anything else is a 400.
    Integer,
    /// A path segment that is the input field `id` (a number) when it is all
    /// digits, else the input field `slug` (a string).
    IdOrSlug,
}

/// One path or query parameter of a REST binding.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    /// Parameter name; also the tool input field (except [`ParamKind::IdOrSlug`]).
    pub name: &'static str,
    /// What it means, for agents.
    pub description: &'static str,
    /// True when the call fails without it. Path parameters are always required.
    pub required: bool,
    /// How it maps to the input JSON.
    pub kind: ParamKind,
    /// An example value, as it appears in a URL.
    pub example: &'static str,
}

impl Param {
    /// The input fields that this parameter fills: `id` and `slug` for
    /// [`ParamKind::IdOrSlug`], else its name. Every view and the router
    /// read this one rule.
    pub(crate) fn keys(&self) -> &[&'static str] {
        match self.kind {
            ParamKind::IdOrSlug => &["id", "slug"],
            ParamKind::Text | ParamKind::Integer => std::slice::from_ref(&self.name),
        }
    }
}

/// Where the tool input of a REST call comes from, besides the path parameters.
#[derive(Debug, Clone, Copy)]
pub enum RestInput {
    /// Query parameters (`GET`, `DELETE`).
    Query(&'static [Param]),
    /// The JSON request body (`POST`, `PUT`, `PATCH`).
    JsonBody,
}

/// How the result of a REST call is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestOutput {
    /// `{ "success": true, "data": … }`, status 200.
    Json,
    /// Like [`RestOutput::Json`], but status 201 when `data.created` is true.
    JsonCreated,
}

/// The REST binding of a tool.
#[derive(Debug, Clone, Copy)]
pub struct Rest {
    /// The method.
    pub method: Method,
    /// The path template, for example `/api/v1/items/{id}`.
    pub path: &'static str,
    /// The `{name}` segments of [`Rest::path`].
    pub path_params: &'static [Param],
    /// Query or body.
    pub input: RestInput,
    /// The success status rule.
    pub output: RestOutput,
}

impl Rest {
    /// A `GET` binding with query parameters and a JSON answer.
    #[must_use]
    pub const fn get(
        path: &'static str,
        path_params: &'static [Param],
        query: &'static [Param],
    ) -> Self {
        Self {
            method: Method::Get,
            path,
            path_params,
            input: RestInput::Query(query),
            output: RestOutput::Json,
        }
    }

    /// A binding whose JSON body is the tool input (without the path parameters).
    #[must_use]
    pub const fn body(method: Method, path: &'static str, path_params: &'static [Param]) -> Self {
        Self {
            method,
            path,
            path_params,
            input: RestInput::JsonBody,
            output: RestOutput::Json,
        }
    }
}
