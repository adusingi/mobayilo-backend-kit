//! `llms.txt`: a plain-text guide for agents (llmstxt.org layout: H1,
//! blockquote summary, details, H2 link lists), generated from the
//! registry so that a new tool appears by itself.
//!
//! Every command line is safe shell: each word that holds registry text or
//! the origin is single-quoted ([`shell_word`]), and path values are
//! percent-encoded (`text::path_segment`). The token header stays in double
//! quotes, so that the shell reads the token variable.

use std::fmt::Write;

use crate::binding::{Access, Method, RestInput};
use crate::http::MAX_BODY_BYTES;
use crate::mcp::PROTOCOL_VERSIONS;
use crate::registry::Registry;
use crate::rest::example_request;
use crate::text::shell_word;
use crate::tool::ToolDef;
use crate::views::card::example_part;

pub(super) fn guide<B: ?Sized>(registry: &Registry<B>, origin: &str) -> String {
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = write_guide(&mut out, registry, origin);
    out
}

fn write_guide<B: ?Sized>(
    out: &mut String,
    registry: &Registry<B>,
    origin: &str,
) -> std::fmt::Result {
    let s = &registry.service;
    let p = &s.paths;
    writeln!(out, "# {}\n", s.title)?;
    writeln!(out, "> {}\n", s.summary)?;
    writeln!(out, "{}\n", s.instructions)?;
    writeln!(out, "## Interfaces\n")?;
    writeln!(
        out,
        "- [MCP server]({origin}{}): Streamable HTTP, stateless, JSON responses. \
         Protocol versions {}. Add it to Claude Code with \
         `claude mcp add --transport http {} {}`.",
        p.mcp,
        PROTOCOL_VERSIONS.join(", "),
        shell_word(s.name),
        shell_word(&format!("{origin}{}", p.mcp))
    )?;
    writeln!(
        out,
        "- [UTCP manual]({origin}{}): HTTP call templates for every tool. Body tools take \
         their JSON input in the `body` argument.",
        p.utcp
    )?;
    writeln!(
        out,
        "- [OpenAPI 3.1]({origin}{}): the REST API. Answers are \
         {{\"success\": true, \"data\": …}} or {{\"success\": false, \"error\": {{\"code\", \"message\"}}}}.",
        p.openapi
    )?;
    writeln!(
        out,
        "- [A2A agent card]({origin}{}): skills = the tools below.",
        p.agent_card
    )?;
    writeln!(
        out,
        "- [A2A endpoint]({origin}{}): JSON-RPC 2.0, A2A 1.0 (header `A2A-Version: 1.0`). \
         `SendMessage` with one data part {{\"skill\": <tool name>, \"input\": <arguments>}}; \
         the answer is a finished task, and the output of the tool is the data part of its \
         artifact. Example below.",
        p.a2a
    )?;
    writeln!(out, "- [This guide]({origin}{})\n", p.llms)?;
    if let Some(first) = registry.tools.first() {
        writeln!(out, "{A2A_EXAMPLE}\n")?;
        writeln!(out, "```sh\n{}\n```\n", a2a_curl(registry, first, origin))?;
    }
    if registry.has_token_tools() {
        writeln!(out, "## Tokens\n")?;
        writeln!(
            out,
            "Some tools need a token: {} Send it as `Authorization: Bearer <token>`; UTCP \
             clients read it from the variable `{}`.\n",
            s.token.how, s.token.variable
        )?;
    }
    writeln!(out, "## Tools\n")?;
    for tool in registry.tools {
        write_tool(out, registry, tool, origin)?;
    }
    writeln!(out, "## Errors and limits\n")?;
    writeln!(
        out,
        "- Every error has a stable code and a message that says what to change.\n\
         - Unknown input fields are refused (invalid_request), so a typo is never dropped silently.\n\
         - Too many calls get HTTP 429 (code rate_limited) with Retry-After.\n\
         - Request bodies up to {} KiB.",
        MAX_BODY_BYTES / 1024
    )?;
    if !s.links.is_empty() {
        writeln!(out, "\n## Docs\n")?;
        for link in s.links {
            writeln!(out, "- [{}]({})", link.title, link.url)?;
        }
    }
    Ok(())
}

/// The line before the A2A example; `testkit::check` finds the example by it.
pub(crate) const A2A_EXAMPLE: &str = "Call a tool over A2A (`SendMessage`):";

/// The `curl` line that calls `tool` with its example over A2A.
fn a2a_curl<B: ?Sized>(registry: &Registry<B>, tool: &ToolDef<B>, origin: &str) -> String {
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"SendMessage","params":{{"message":{{"messageId":"1","role":"ROLE_USER","parts":[{{"data":{}}}]}}}}}}"#,
        example_part(tool)
    );
    let url = format!("{origin}{}", registry.service.paths.a2a);
    format!(
        "curl -s {} -H {}{} -H {} -d {}",
        shell_word(&url),
        shell_word("A2A-Version: 1.0"),
        token_header(registry, tool),
        shell_word("content-type: application/json"),
        shell_word(&body)
    )
}

/// The `Authorization` option of a `curl` line for a token tool, else
/// nothing. The variable stays in double quotes, so the shell reads it.
fn token_header<B: ?Sized>(registry: &Registry<B>, tool: &ToolDef<B>) -> String {
    if tool.access == Access::Token {
        format!(
            " -H \"Authorization: Bearer ${{{}}}\"",
            registry.service.token.variable
        )
    } else {
        String::new()
    }
}

fn write_tool<B: ?Sized>(
    out: &mut String,
    registry: &Registry<B>,
    tool: &ToolDef<B>,
    origin: &str,
) -> std::fmt::Result {
    writeln!(out, "### {}\n", tool.name)?;
    writeln!(out, "{}\n", tool.description)?;
    let example = tool.example_input();
    let request = example_request(tool, &example);
    let url = format!("{origin}{}", request.path);
    let token = tool.access == Access::Token;
    let auth = token_header(registry, tool);
    let method = match tool.rest.method {
        Method::Get => String::new(),
        m => format!(" -X {}", m.as_str()),
    };
    let curl = match tool.rest.input {
        RestInput::JsonBody => {
            format!(
                "curl -s{method} {}{auth} -H {} -d {}",
                shell_word(&url),
                shell_word("content-type: application/json"),
                shell_word(&request.body.to_string())
            )
        }
        RestInput::Query(_) => {
            let query: String = form_urlencoded::Serializer::new(String::new())
                .extend_pairs(request.query)
                .finish();
            let sep = if query.is_empty() { "" } else { "?" };
            format!(
                "curl -s{method} {}{auth}",
                shell_word(&format!("{url}{sep}{query}"))
            )
        }
    };
    let access = if token { "needs a token" } else { "public" };
    writeln!(
        out,
        "REST: `{} {}` ({access})\n",
        tool.rest.method.as_str(),
        tool.rest.path
    )?;
    writeln!(out, "```sh\n{curl}\n```\n")?;
    writeln!(
        out,
        "MCP `tools/call` params:\n\n```json\n{{\"name\": \"{}\", \"arguments\": {example}}}\n```\n",
        tool.name
    )
}
