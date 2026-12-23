//! One tool registry, every agent interface.
//!
//! A product defines each tool once, as a type that implements [`Tool`]:
//! name, title, agent description, typed input and output (serde and
//! `schemars`), REST binding, access, effects, tags, an example and a
//! handler on the product's backend `B` (usually a `dyn` trait of the
//! product). [`ToolDef::of`] erases the types, and a [`Registry`] holds the
//! list with the [`Service`] that it belongs to.
//!
//! Every interface is a pure function of the registry and of the origin
//! that the host gives with the request ([`Request::origin`]):
//!
//! - REST dispatch: path and query parameters or a JSON body, the
//!   `success` envelope ([`Registry::handle`]).
//! - OpenAPI 3.1 ([`Registry::openapi`]).
//! - MCP over stateless Streamable HTTP, revisions [`mcp::PROTOCOL_VERSIONS`]
//!   ([`Registry::handle`], [`Registry::mcp_tools`]).
//! - A UTCP 1.0 manual ([`Registry::utcp_manual`]).
//! - A2A 1.0 over JSON-RPC: a message names a tool, the answer is a
//!   finished task ([`Registry::handle`]), and the agent card that lists
//!   the endpoint ([`Registry::agent_card`]).
//! - `llms.txt` ([`Registry::llms_txt`]).
//!
//! The crate does no I/O: no HTTP client, no runtime, no clock. The host
//! copies its request into [`Request`], decides about the caller
//! ([`Admission`]), calls [`Registry::handle`] and sends the [`Response`] of
//! the [`Answer`]; the [`Report`] of the answer feeds its usage metrics.

// The unit tests of `testkit` include the neutral registry of `tests/`,
// which names this crate by its name.
#[cfg(all(test, feature = "testkit"))]
extern crate self as agent_surface;

pub mod a2a;
mod binding;
mod error;
mod http;
pub mod mcp;
mod registry;
pub mod rest;
mod rpc;
mod schema;
mod serve;
mod text;
mod tool;
mod views;

#[cfg(feature = "testkit")]
pub mod testkit;

#[cfg(all(test, feature = "testkit"))]
mod fixtures;

pub use binding::{Access, Effects, Method, Param, ParamKind, Rest, RestInput, RestOutput};
pub use error::{ErrorBody, ErrorKind, ToolError};
pub use http::{
    Admission, Answer, Context, Interface, MAX_BODY_BYTES, Report, Request, Response,
    SURFACE_HEADER,
};
pub use registry::{Link, Paths, Registry, Service, TokenHelp};
pub use schema::{nest_schema, schema_settings};
pub use tool::{Tool, ToolDef, ToolFuture};
pub use views::{UTCP_VERSION, mcp_tool};
