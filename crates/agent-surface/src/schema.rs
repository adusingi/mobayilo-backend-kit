//! JSON Schema generation rules for every agent-facing schema.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde_json::Value;

/// A self-contained root schema of `T` (JSON Schema 2020-12, `$defs` inside).
pub(crate) fn root_schema<T: JsonSchema>() -> Schema {
    SchemaGenerator::new(schema_settings(SchemaSettings::draft2020_12()))
        .into_root_schema_for::<T>()
}

/// `base` plus the rules that every agent-facing schema follows.
#[must_use]
pub fn schema_settings(base: SchemaSettings) -> SchemaSettings {
    base.with_transform(portable)
}

/// Make schemars output portable across agent clients: number formats that
/// are not JSON Schema formats (`int64`, `uint32`, `double`, …) are dropped;
/// the `minimum`/`maximum` keywords carry the limits. `"default": null` (what
/// an optional field defaults to anyway) is dropped too: the TypeScript UTCP
/// client refuses `null` values in a manual.
fn portable(schema: &mut Schema) {
    if let Some(obj) = schema.as_object_mut() {
        if obj.get("default").is_some_and(Value::is_null) {
            obj.remove("default");
        }
        let numeric = |f: &str| {
            matches!(f, "double" | "float") || f.trim_start_matches('u').starts_with("int")
        };
        if obj
            .get("format")
            .and_then(Value::as_str)
            .is_some_and(numeric)
        {
            obj.remove("format");
        }
    }
    schemars::transform::transform_subschemas(&mut portable, schema);
}

/// Wrap a root schema in an outer object (`wrap` builds it around the inner
/// schema). The inner `$defs` move to the outer root, so `#/$defs/…`
/// references stay valid; `$schema` is dropped from the inner part.
#[must_use]
pub fn nest_schema(schema: &Value, wrap: impl FnOnce(Value) -> Value) -> Value {
    let mut inner = schema.clone();
    let defs = inner.as_object_mut().and_then(|o| {
        o.remove("$schema");
        o.remove("$defs")
    });
    let mut outer = wrap(inner);
    if let (Some(defs), Some(obj)) = (defs, outer.as_object_mut()) {
        obj.insert("$defs".into(), defs);
    }
    outer
}
