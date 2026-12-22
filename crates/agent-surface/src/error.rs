//! The one error a tool call returns, whatever the interface.

use schemars::JsonSchema;
use serde::Serialize;

/// What kind of failure a [`ToolError`] is. Each interface maps it to its own
/// form: an HTTP status for REST, a result with `isError` for MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The input is not valid (HTTP 400).
    InvalidInput,
    /// The caller has no valid credential (HTTP 401).
    Unauthorized,
    /// The credential may not do this (HTTP 403).
    Forbidden,
    /// The record or route does not exist (HTTP 404).
    NotFound,
    /// The route exists, but not for this HTTP method (HTTP 405).
    MethodNotAllowed,
    /// The write breaks a uniqueness rule (HTTP 409).
    Conflict,
    /// The request is too large (HTTP 413).
    TooLarge,
    /// Too many calls (HTTP 429).
    RateLimited,
    /// A service that the backend depends on failed (HTTP 502).
    Upstream,
    /// Anything else (HTTP 500). The message carries no detail.
    Internal,
}

impl ErrorKind {
    /// The HTTP status of this kind.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::InvalidInput => 400,
            Self::Unauthorized => 401,
            Self::Forbidden => 403,
            Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::Conflict => 409,
            Self::TooLarge => 413,
            Self::RateLimited => 429,
            Self::Upstream => 502,
            Self::Internal => 500,
        }
    }
}

/// A failed tool call: a kind, a stable snake_case code and a message for
/// the caller. A message describes the caller's input only; the backend logs
/// internal details and never returns them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolError {
    /// The kind (it gives the HTTP status).
    pub kind: ErrorKind,
    /// Stable machine-readable code, for example `not_found`.
    pub code: &'static str,
    /// What went wrong, in plain words.
    pub message: String,
}

impl ToolError {
    /// An error of `kind` with this code and message.
    #[must_use]
    pub fn new(kind: ErrorKind, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            code,
            message: message.into(),
        }
    }

    /// 400 `invalid_request`.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidInput, "invalid_request", message)
    }

    /// 404 `not_found`.
    #[must_use]
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::NotFound, "not_found", message)
    }

    /// 409 `conflict`.
    #[must_use]
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Conflict, "conflict", message)
    }

    /// 500 `internal_error`, with no detail.
    #[must_use]
    pub fn internal() -> Self {
        Self::new(
            ErrorKind::Internal,
            "internal_error",
            "Internal error; retry later",
        )
    }

    /// The HTTP status.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.kind.status()
    }
}

/// The `error` object of a failed call, as every interface sends it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ErrorBody {
    /// Stable machine-readable code, for example `invalid_request`,
    /// `not_found`, `unauthorized` or `rate_limited`.
    pub code: String,
    /// What went wrong, in plain words.
    pub message: String,
}

impl From<&ToolError> for ErrorBody {
    fn from(err: &ToolError) -> Self {
        Self {
            code: err.code.to_owned(),
            message: err.message.clone(),
        }
    }
}
