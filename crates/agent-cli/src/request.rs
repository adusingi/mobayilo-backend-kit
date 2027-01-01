//! From a tool input to one call of the server.

use agent_surface::rest::client_request;
use agent_surface::{Access, ToolDef};
use cli_base::{ApiCall, CliError, Session};
use serde_json::Value;
use serde_json::value::RawValue;

/// The call of `tool` with `input`.
pub(crate) fn request<B: ?Sized>(tool: &ToolDef<B>, input: &Value) -> Result<ApiCall, CliError> {
    let request = client_request(tool, input).map_err(|e| CliError::usage(e.message))?;
    Ok(ApiCall {
        method: tool.rest.method.as_str(),
        target: request.target(),
        body: request.body.map(|body| body.to_string()),
        repeatable: tool.effects.read_only || tool.effects.idempotent,
    })
}

/// True when the token goes with a call of `tool`.
pub(crate) fn needs_token<B: ?Sized>(tool: &ToolDef<B>) -> bool {
    tool.access == Access::Token
}

/// Calls `tool` with `input` and gives the data of the answer, for a command
/// that a product writes by hand. The token goes with the call only when the
/// tool needs it.
///
/// It asks no question: for a tool that can remove data, call
/// [`Session::confirm`] first.
///
/// # Errors
/// `usage_error` (exit 2) when a value cannot be a part of the path, and the
/// errors of [`Session::call`].
pub fn call<B: ?Sized>(
    session: &Session,
    tool: &ToolDef<B>,
    input: &Value,
) -> Result<Box<RawValue>, CliError> {
    session.call(&request(tool, input)?, needs_token(tool))
}

/// Shows the request that [`call`] makes, and sends nothing.
///
/// # Errors
/// As [`call`], and the errors of [`Session::dry_run`].
pub fn dry_run<B: ?Sized>(
    session: &Session,
    tool: &ToolDef<B>,
    input: &Value,
) -> Result<(), CliError> {
    session.dry_run(&request(tool, input)?, needs_token(tool))
}
