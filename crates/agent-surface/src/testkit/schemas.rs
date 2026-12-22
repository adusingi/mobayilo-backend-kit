//! Schema rules: self-contained object schemas, every `$ref` resolves, and
//! a resolver so that schemas from different documents compare.

use serde_json::Value;

use crate::tool::ToolDef;
use crate::views::body_schema_root;

/// Input and output are object schemas whose references all resolve inside
/// them, without number formats that agent clients refuse; an inlined REST
/// body has no `$defs`.
pub(super) fn check_tool<B: ?Sized>(t: &ToolDef<B>, problems: &mut Vec<String>) {
    for (what, schema) in [("input", t.input_schema()), ("output", t.output_schema())] {
        let v = schema.to_value();
        if v["type"] != "object" {
            problems.push(format!("{}: the {what} schema is not an object", t.name));
        }
        for r in dangling(&v, &v) {
            problems.push(format!("{}: the {what} schema has a dangling {r}", t.name));
        }
        let text = v.to_string();
        for bad in [
            "\"int64\"",
            "\"uint32\"",
            "\"uint64\"",
            "\"int32\"",
            "\"double\"",
        ] {
            if text.contains(bad) {
                problems.push(format!(
                    "{}: the {what} schema has the format {bad}",
                    t.name
                ));
            }
        }
    }
    if !t.rest.path_params.is_empty() && body_schema_root(t).get("$defs").is_some() {
        problems.push(format!(
            "{}: a body tool with path parameters needs an input without $defs",
            t.name
        ));
    }
}

/// Every `$ref` in `schema` that does not resolve inside `root`.
pub(super) fn dangling(schema: &Value, root: &Value) -> Vec<String> {
    let mut out = Vec::new();
    walk(schema, &mut |v| {
        if let Some(Value::String(r)) = v.get("$ref") {
            let target = r.strip_prefix('#').and_then(|p| root.pointer(p));
            if target.is_none() {
                out.push(r.clone());
            }
        }
    });
    out
}

fn walk(v: &Value, f: &mut impl FnMut(&Value)) {
    match v {
        Value::Object(map) => {
            f(v);
            map.values().for_each(|x| walk(x, f));
        }
        Value::Array(items) => items.iter().for_each(|x| walk(x, f)),
        _ => {}
    }
}

/// `schema` with every `$ref` (into `root`) replaced by its target, and
/// without `$schema`, `$defs` and the root `title`, so that schemas from
/// different documents compare. A dangling reference becomes `null`.
pub(super) fn resolve(schema: &Value, root: &Value) -> Value {
    let mut v = resolve_refs(schema, root, 0);
    if let Some(map) = v.as_object_mut() {
        map.remove("title");
    }
    v
}

fn resolve_refs(schema: &Value, root: &Value, depth: usize) -> Value {
    if depth > 32 {
        return Value::Null;
    }
    match schema {
        Value::Object(map) => {
            if let Some(Value::String(r)) = map.get("$ref") {
                let target = r.strip_prefix('#').and_then(|p| root.pointer(p));
                return target.map_or(Value::Null, |t| resolve_refs(t, root, depth + 1));
            }
            map.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "$schema" | "$defs"))
                .map(|(k, v)| (k.clone(), resolve_refs(v, root, depth + 1)))
                .collect()
        }
        Value::Array(items) => items
            .iter()
            .map(|v| resolve_refs(v, root, depth + 1))
            .collect(),
        other => other.clone(),
    }
}
