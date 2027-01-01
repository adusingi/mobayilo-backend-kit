//! What a JSON Schema says about one value of the command line.

use serde_json::Value;

/// How deep a schema is followed. A type that holds itself has no end.
const DEPTH: usize = 8;

/// The kind of a value on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    Text,
    /// A whole number that is not negative.
    Count,
    /// A whole number.
    Integer,
    Number,
    YesNo,
    /// One of these texts.
    Choice(Vec<String>),
    /// The flag repeats.
    List(Box<Self>),
    /// Everything else: JSON text.
    Json,
}

/// The kind of the value that `node` describes, and whether it can be `null`.
/// `root` is the whole schema, where a `$ref` points to.
pub(crate) fn kind(root: &Value, node: &Value) -> (Kind, bool) {
    look(root, node, DEPTH)
}

fn look(root: &Value, node: &Value, depth: usize) -> (Kind, bool) {
    let Some(depth) = depth.checked_sub(1) else {
        return (Kind::Json, false);
    };
    if let Some(name) = node["$ref"].as_str() {
        let target = root.pointer(name.trim_start_matches('#'));
        return target.map_or((Kind::Json, false), |node| look(root, node, depth));
    }
    for word in ["anyOf", "oneOf", "allOf"] {
        if let Some(parts) = node[word].as_array() {
            let (null, parts): (Vec<&Value>, Vec<&Value>) =
                parts.iter().partition(|part| part["type"] == "null");
            let parts: Vec<_> = parts.iter().map(|p| look(root, p, depth)).collect();
            let nullable = !null.is_empty() || parts.iter().any(|(_, nullable)| *nullable);
            return (one(parts.into_iter().map(|(kind, _)| kind)), nullable);
        }
    }
    if let Some(text) = node["const"].as_str() {
        return (Kind::Choice(vec![text.to_owned()]), false);
    }
    let types: Vec<&str> = match &node["type"] {
        Value::String(name) => vec![name],
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let nullable = types.contains(&"null");
    if let Some(values) = node["enum"].as_array() {
        let (null, values): (Vec<&Value>, Vec<&Value>) = values.iter().partition(|v| v.is_null());
        let texts = values.iter().map(|v| v.as_str().map(str::to_owned));
        if let Some(texts) = texts.collect::<Option<Vec<_>>>() {
            return (Kind::Choice(texts), nullable || !null.is_empty());
        }
    }
    let types: Vec<&str> = types.into_iter().filter(|name| *name != "null").collect();
    let kind = match types[..] {
        ["string"] => Kind::Text,
        ["integer"] if node["minimum"].as_f64().is_some_and(|least| least >= 0.0) => Kind::Count,
        ["integer"] => Kind::Integer,
        ["number"] => Kind::Number,
        ["boolean"] => Kind::YesNo,
        ["array"] => match look(root, &node["items"], depth) {
            (Kind::Json | Kind::List(_) | Kind::YesNo, _) | (_, true) => Kind::Json,
            (item, _) => Kind::List(Box::new(item)),
        },
        _ => Kind::Json,
    };
    (kind, nullable)
}

/// One kind for a value that can have several forms.
fn one(mut kinds: impl Iterator<Item = Kind>) -> Kind {
    let Some(first) = kinds.next() else {
        return Kind::Json;
    };
    kinds.fold(first, |all, kind| match (all, kind) {
        (Kind::Choice(mut all), Kind::Choice(more)) => {
            all.extend(more);
            Kind::Choice(all)
        }
        (Kind::Text | Kind::Choice(_), Kind::Text | Kind::Choice(_)) => Kind::Text,
        _ => Kind::Json,
    })
}

/// True when a value of `node` can have the field `path` (`owner.name`).
#[cfg(feature = "testkit")]
pub(crate) fn has(root: &Value, node: &Value, path: &str) -> bool {
    let (name, rest) = path
        .split_once('.')
        .map_or((path, None), |(n, r)| (n, Some(r)));
    forms(root, node, DEPTH).iter().any(|node| {
        let field = &node["properties"][name];
        !field.is_null() && rest.is_none_or(|rest| has(root, field, rest))
    })
}

/// The schemas of the records when a value of `root` is a list, or holds one.
#[cfg(feature = "testkit")]
pub(crate) fn records(root: &Value) -> Vec<&Value> {
    let mut records = Vec::new();
    for node in forms(root, root, DEPTH) {
        let fields = node["properties"].as_object().into_iter().flatten();
        let fields = fields.flat_map(|(_, field)| forms(root, field, DEPTH));
        for list in std::iter::once(node).chain(fields) {
            if !list["items"].is_null() {
                records.push(&list["items"]);
            }
        }
    }
    records
}

/// `node` without `$ref` and without a choice between forms.
#[cfg(feature = "testkit")]
fn forms<'a>(root: &'a Value, node: &'a Value, depth: usize) -> Vec<&'a Value> {
    let Some(depth) = depth.checked_sub(1) else {
        return Vec::new();
    };
    if let Some(name) = node["$ref"].as_str() {
        let target = root.pointer(name.trim_start_matches('#'));
        return target.map_or_else(Vec::new, |node| forms(root, node, depth));
    }
    let parts = ["anyOf", "oneOf", "allOf"].iter();
    let parts = parts.filter_map(|word| node[*word].as_array()).flatten();
    let mut all: Vec<&Value> = parts.flat_map(|part| forms(root, part, depth)).collect();
    all.push(node);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_form_of_a_schema_has_its_kind() {
        let root = json!({ "$defs": {
            "Level": { "oneOf": [
                { "const": "low", "type": "string", "description": "Later" },
                { "const": "high", "type": "string" } ] },
            "State": { "type": "string", "enum": ["open", "done"] },
            "Tree": { "anyOf": [{ "$ref": "#/$defs/Tree" }, { "type": "null" }] },
        }});
        let choice = |a: &str, b: &str| Kind::Choice(vec![a.into(), b.into()]);
        for (node, want, nullable) in [
            (json!({ "type": "string" }), Kind::Text, false),
            (json!({ "type": ["string", "null"] }), Kind::Text, true),
            (
                json!({ "type": "integer", "minimum": 0 }),
                Kind::Count,
                false,
            ),
            (
                json!({ "type": "integer", "minimum": -3 }),
                Kind::Integer,
                false,
            ),
            (json!({ "type": "integer" }), Kind::Integer, false),
            (json!({ "type": ["number", "null"] }), Kind::Number, true),
            (json!({ "type": "boolean" }), Kind::YesNo, false),
            (
                json!({ "$ref": "#/$defs/State" }),
                choice("open", "done"),
                false,
            ),
            (
                json!({ "$ref": "#/$defs/Level" }),
                choice("low", "high"),
                false,
            ),
            (
                json!({ "anyOf": [{ "$ref": "#/$defs/State" }, { "type": "null" }] }),
                choice("open", "done"),
                true,
            ),
            (
                json!({ "allOf": [{ "$ref": "#/$defs/State" }] }),
                choice("open", "done"),
                false,
            ),
            (
                json!({ "type": ["string", "null"], "enum": ["a", "b", null] }),
                choice("a", "b"),
                true,
            ),
            (
                json!({ "type": "array", "items": { "$ref": "#/$defs/State" } }),
                Kind::List(Box::new(choice("open", "done"))),
                false,
            ),
            (
                json!({ "type": "array", "items": { "type": "object" } }),
                Kind::Json,
                false,
            ),
            (
                json!({ "anyOf": [{ "type": "string" }, { "type": "integer" }] }),
                Kind::Json,
                false,
            ),
            (json!({ "type": "object" }), Kind::Json, false),
            (json!({ "$ref": "#/$defs/Nothing" }), Kind::Json, false),
            (json!({ "$ref": "#/$defs/Tree" }), Kind::Json, true),
            (json!(true), Kind::Json, false),
        ] {
            assert_eq!(kind(&root, &node), (want, nullable), "{node}");
        }
    }
}
