//! `llms.txt`: a plain-text guide for agents (llmstxt.org layout: H1,
//! blockquote summary, details, H2 link lists), generated from the
//! registry so that a new tool appears by itself.
//!
//! Every command line is safe shell: each word that holds registry text or
//! the origin is single-quoted ([`shell_word`]), and path values are
//! percent-encoded ([`path_segment`]). The token header stays in double
//! quotes, so that the shell reads the token variable.

use std::fmt::Write;

use serde_json::Value;

use crate::binding::{Access, Method, RestInput};
use crate::http::MAX_BODY_BYTES;
use crate::mcp::PROTOCOL_VERSIONS;
use crate::registry::Registry;
use crate::text::{path_segment, shell_word};
use crate::tool::ToolDef;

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
    writeln!(out, "- [This guide]({origin}{})\n", p.llms)?;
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

fn write_tool<B: ?Sized>(
    out: &mut String,
    registry: &Registry<B>,
    tool: &ToolDef<B>,
    origin: &str,
) -> std::fmt::Result {
    writeln!(out, "### {}\n", tool.name)?;
    writeln!(out, "{}\n", tool.description)?;
    let example = tool.example_input();
    let mut path = tool.rest.path.to_owned();
    let mut body = example.clone();
    for p in tool.rest.path_params {
        let value = example
            .get(p.name)
            .map_or_else(|| p.example.to_owned(), plain);
        path = path.replace(&format!("{{{}}}", p.name), &path_segment(&value));
        if let Some(obj) = body.as_object_mut() {
            obj.remove(p.name);
        }
    }
    let url = format!("{origin}{path}");
    let token = tool.access == Access::Token;
    let auth = if token {
        format!(
            " -H \"Authorization: Bearer ${{{}}}\"",
            registry.service.token.variable
        )
    } else {
        String::new()
    };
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
                shell_word(&body.to_string())
            )
        }
        RestInput::Query(params) => {
            let pairs: Vec<(&str, String)> = params
                .iter()
                .filter_map(|p| example.get(p.name).map(|v| (p.name, plain(v))))
                .collect();
            let query: String = form_urlencoded::Serializer::new(String::new())
                .extend_pairs(pairs)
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

/// A JSON scalar as plain text (strings without quotes).
fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}
