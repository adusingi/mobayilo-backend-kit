//! The plain request and response structs of the crate, the host's access
//! decision and the usage report. No HTTP library: the host copies its own
//! request into [`Request`] and its answer out of [`Response`].

use std::fmt;

use serde::Serialize;

/// Largest request body that the crate reads (64 KiB): far above any real
/// tool input. A larger body is a 413.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// The header that a UTCP call template (`utcp`) and a command line (`cli`)
/// send, so that a report can tell their calls from other REST calls.
pub const SURFACE_HEADER: &str = "X-Agent-Surface";

/// An HTTP request, as the host received it.
///
/// Its `Debug` form shows the method, the origin, the path, the header
/// names, the query parameter names and the body length, never a header
/// value, a query value or the body: they can hold a token.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// The method, in capitals (`GET`). Pass the real method, not a default.
    pub method: String,
    /// The configured public origin of the service, for example
    /// `https://example.com`: the links and commands of the views point
    /// there, and it is the own origin of the MCP browser origin rule. Never
    /// build it from the request URL or the `Host` header: in DNS rebinding
    /// the `Host` is the attacker's name, so the rule would accept the
    /// attacker's page.
    pub origin: String,
    /// The path, still percent-encoded, for example `/api/v1/items/42`.
    pub path: String,
    /// The raw query string, without `?`.
    pub query: String,
    /// The headers, in any case; the first one of a name counts.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Request {
    /// A request without headers or body. `target` is the path and query,
    /// for example `/api/v1/items?limit=5`.
    #[must_use]
    pub fn new(method: &str, origin: &str, target: &str) -> Self {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        Self {
            method: method.to_owned(),
            origin: origin.to_owned(),
            path: path.to_owned(),
            query: query.to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// The same request with one more header.
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// The same request with this body.
    #[must_use]
    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// The first value of header `name` (case-insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The decoded query parameters, in order.
    pub(crate) fn query_pairs(&self) -> Vec<(String, String)> {
        form_urlencoded::parse(self.query.as_bytes())
            .into_owned()
            .collect()
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let headers: Vec<&str> = self.headers.iter().map(|(k, _)| k.as_str()).collect();
        // A part without `=` is a value too (a bare token), so it is left out.
        let query: Vec<String> = self
            .query
            .split('&')
            .filter_map(|part| part.split_once('='))
            .map(|(name, _)| {
                form_urlencoded::parse(name.as_bytes())
                    .map(|(k, _)| k)
                    .collect()
            })
            .collect();
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("origin", &self.origin)
            .field("path", &self.path)
            .field("query_names", &query)
            .field("header_names", &headers)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// An HTTP response for the host to send as it is.
///
/// Its `Debug` form shows the status, the headers and the body length,
/// never the body: a tool output can hold a secret.
#[derive(Clone, PartialEq, Eq)]
pub struct Response {
    /// The status.
    pub status: u16,
    /// The headers, lowercase names.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Response {
    /// A response without a body.
    #[must_use]
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// A JSON response (`application/json`).
    #[must_use]
    pub fn json(status: u16, value: &impl Serialize) -> Self {
        let body = serde_json::to_vec(value).unwrap_or_default();
        Self::empty(status)
            .header("content-type", "application/json")
            .with_body(body)
    }

    /// The same response with one more header. Control characters (CR,
    /// LF, NUL, tab and the rest) are removed from `value`: every header
    /// value of the crate, a host challenge or [`TokenHelp`](crate::TokenHelp)
    /// text included, goes through here.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        let value = crate::text::header_value(&value.into());
        self.headers.push((name.to_owned(), value));
        self
    }

    /// The same response with this body.
    #[must_use]
    pub fn with_body(mut self, body: Vec<u8>) -> Self {
        self.body = body;
        self
    }

    /// The first value of header `name` (case-insensitive).
    #[must_use]
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// What the host decided about the caller, before dispatch. The crate does
/// no token lookup and counts nothing; it writes the answer of the decision.
///
/// A caller that is refused needs no body: leave [`Request::body`] empty. Each
/// interface then answers in its own form, without the id of the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// No credential was sent. Public tools run; a token tool is a 401 with
    /// the challenge of [`TokenHelp`](crate::TokenHelp).
    Anonymous,
    /// The credential is valid and may call what this request calls.
    Allowed,
    /// 401 with this `WWW-Authenticate` value (for example a credential
    /// that is not valid). It applies to every tool, public ones too.
    Unauthorized {
        /// The `WWW-Authenticate` header value. Control characters are
        /// removed before it is sent ([`Response::header`]).
        challenge: String,
    },
    /// 403: the credential is valid but may not call this tool.
    Forbidden,
    /// 429 with `Retry-After` in seconds.
    RateLimited {
        /// Seconds until the caller may retry.
        retry_after_secs: u32,
    },
}

/// What one dispatch needs besides the request.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a, B: ?Sized> {
    /// The backend that runs the tools, made for this request.
    pub backend: &'a B,
    /// The host's decision about the caller.
    pub admission: &'a Admission,
    /// More browser origins that may call the MCP and A2A endpoints,
    /// exactly as a browser sends them (`https://inspector.example`).
    pub allowed_origins: &'a [&'a str],
}

/// The interface of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interface {
    /// A REST route without a known `X-Agent-Surface`.
    Rest,
    /// A REST route with `X-Agent-Surface: utcp` (a UTCP call template).
    Utcp,
    /// A REST route with `X-Agent-Surface: cli` (a command line, for example
    /// one that the crate `agent-cli` makes).
    Cli,
    /// The MCP endpoint.
    Mcp,
    /// The A2A endpoint (JSON-RPC, A2A 1.0).
    A2a,
}

impl Interface {
    /// `rest`, `utcp`, `cli`, `mcp` or `a2a`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Utcp => "utcp",
            Self::Cli => "cli",
            Self::Mcp => "mcp",
            Self::A2a => "a2a",
        }
    }
}

/// One call, for the host's usage metrics. It holds no argument, no
/// address and no text of the caller except the cleaned MCP client name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// A registry tool name, `initialize`, or `unknown` (an MCP `tools/call`
    /// or an A2A `SendMessage` of a name that is not in the registry).
    pub call: &'static str,
    /// The interface.
    pub interface: Interface,
    /// `ok`, or the stable error code of the failure.
    pub outcome: &'static str,
    /// The MCP `clientInfo.name`, when the client sent one: printable ASCII
    /// only, at most 64 bytes.
    pub client: Option<String>,
}

/// The answer of a dispatch: the response, and the report of the call when
/// the request was a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The response to send.
    pub response: Response,
    /// The usage report, for a tool call (REST, UTCP, MCP or A2A) or an
    /// MCP `initialize`.
    pub report: Option<Report>,
}
