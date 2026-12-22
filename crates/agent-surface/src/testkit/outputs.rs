//! The output side of one tool in every view, and the UTCP call template
//! against the REST binding: the parts that the input checks of
//! [`super::views`] do not reach.

use super::schemas::resolve;
use super::views::Documents;
use crate::binding::RestOutput;
use crate::tool::ToolDef;

/// Tool `t` at index `i`: the same output schema in OpenAPI (each success
/// status), MCP and UTCP, and a UTCP template with the REST method and URL.
pub(super) fn check<B: ?Sized>(
    t: &ToolDef<B>,
    d: &Documents,
    i: usize,
    problems: &mut Vec<String>,
) {
    let n = t.name;
    let root = t.output_schema().to_value();
    let output = resolve(&root, &root);
    let op = &d.openapi["paths"][t.rest.path][t.rest.method.as_str().to_ascii_lowercase()];
    let mut statuses = vec!["200"];
    if t.rest.output == RestOutput::JsonCreated {
        statuses.push("201");
    }
    let openapi_same = statuses.iter().all(|status| {
        let schema = &op["responses"][status]["content"]["application/json"]["schema"];
        resolve(&schema["properties"]["data"], &d.openapi) == output
    });
    if !openapi_same {
        problems.push(format!("{n}: the OpenAPI output schema differs"));
    }
    let mcp = &d.mcp[i]["outputSchema"];
    if resolve(mcp, mcp) != output {
        problems.push(format!("{n}: the MCP output schema differs"));
    }
    let utcp = &d.utcp["tools"][i];
    let outputs = &utcp["outputs"];
    if resolve(&outputs["properties"]["data"], outputs) != output {
        problems.push(format!("{n}: the UTCP output schema differs"));
    }
    let template = &utcp["tool_call_template"];
    let got = (
        template["http_method"].as_str().unwrap_or_default(),
        template["url"].as_str().unwrap_or_default(),
    );
    let url = format!("{}{}", d.origin, t.rest.path);
    let want = (t.rest.method.as_str(), url.as_str());
    if got != want {
        problems.push(format!(
            "{n}: the UTCP call is {} {}, not {} {}",
            got.0, got.1, want.0, want.1
        ));
    }
}
