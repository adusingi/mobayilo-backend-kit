//! The [`Registry`]: the tools of a product and the [`Service`] that they
//! belong to. Every view and every dispatcher reads only this value.

use std::fmt;

use crate::tool::ToolDef;

/// A titled link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    /// What the link is, for people and agents.
    pub title: &'static str,
    /// An absolute URL.
    pub url: &'static str,
}

/// How a caller gets and sends a token for [`Access::Token`](crate::Access::Token) tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenHelp {
    /// Where and how to get a token, in one or two sentences.
    pub how: &'static str,
    /// The variable that holds the token in a UTCP client and in the
    /// `curl` examples of `llms.txt`, for example `EXAMPLE_TOKEN`. A shell
    /// variable name (ASCII letters, digits and `_`, not a digit first), as
    /// the `curl` lines read it as `${EXAMPLE_TOKEN}` inside double quotes;
    /// `testkit::check` refuses another one.
    pub variable: &'static str,
    /// The `WWW-Authenticate` value of a 401 for a token tool that was
    /// called without a credential, for example `Bearer realm="example"`.
    /// Control characters are removed before it is sent.
    pub challenge: &'static str,
}

/// The paths where the views are served, on [`Request::origin`](crate::Request::origin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paths {
    /// Prefix of the REST routes; a request under it that matches no tool is a 404.
    pub api: &'static str,
    /// The OpenAPI document.
    pub openapi: &'static str,
    /// The MCP endpoint.
    pub mcp: &'static str,
    /// The A2A endpoint (JSON-RPC, A2A 1.0).
    pub a2a: &'static str,
    /// The UTCP manual.
    pub utcp: &'static str,
    /// The A2A agent card.
    pub agent_card: &'static str,
    /// The plain-text guide for agents.
    pub llms: &'static str,
}

impl Paths {
    /// `/api/v1`, `/api/v1/openapi.json`, `/mcp`, `/a2a`, `/utcp`,
    /// `/.well-known/agent-card.json` and `/llms.txt`.
    pub const DEFAULT: Self = Self {
        api: "/api/v1",
        openapi: "/api/v1/openapi.json",
        mcp: "/mcp",
        a2a: "/a2a",
        utcp: "/utcp",
        agent_card: "/.well-known/agent-card.json",
        llms: "/llms.txt",
    };
}

/// What the service is. The origin is not here: the host gives its configured
/// origin with each request ([`Request::origin`](crate::Request::origin)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    /// Technical name: MCP `serverInfo.name`, the UTCP call template name.
    pub name: &'static str,
    /// Display name: the A2A card name, the H1 of `llms.txt`, the OpenAPI title.
    pub title: &'static str,
    /// Version of the agent interface.
    pub version: &'static str,
    /// One sentence: MCP `serverInfo.description`, the `llms.txt` summary.
    pub summary: &'static str,
    /// What the service is and how an agent uses it: the MCP `instructions`,
    /// the A2A card description, the OpenAPI description and the top of `llms.txt`.
    pub instructions: &'static str,
    /// The A2A card provider (organization and URL), if any.
    pub provider: Option<Link>,
    /// More documentation, listed in `llms.txt`.
    pub links: &'static [Link],
    /// How to get and send a token.
    pub token: TokenHelp,
    /// Where the views are served.
    pub paths: Paths,
}

/// The tools of a product and its [`Service`].
pub struct Registry<B: ?Sized + 'static> {
    /// What the service is.
    pub service: Service,
    /// Every tool, in the order that the interfaces list them.
    pub tools: &'static [ToolDef<B>],
}

impl<B: ?Sized + 'static> Registry<B> {
    /// A registry of `tools`, in this order.
    #[must_use]
    pub const fn new(service: Service, tools: &'static [ToolDef<B>]) -> Self {
        Self { service, tools }
    }

    /// The tool called `name`.
    #[must_use]
    pub fn tool(&self, name: &str) -> Option<&'static ToolDef<B>> {
        self.tools.iter().find(|t| t.name == name)
    }

    /// True when at least one tool needs a token.
    pub(crate) fn has_token_tools(&self) -> bool {
        self.tools.iter().any(|t| t.access == crate::Access::Token)
    }
}

impl<B: ?Sized> fmt::Debug for Registry<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registry")
            .field("service", &self.service.name)
            .field("tools", &self.tools)
            .finish()
    }
}
