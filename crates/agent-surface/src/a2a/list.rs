//! `ListTasks` (A2A 1.0, `ListTasksRequest`): an empty page, because no task
//! is kept, after a check of every filter, as the standard asks (3.3.2). A
//! bad filter is `-32602` with its field, not an empty list.
//!
//! Integers are read as ProtoJSON numbers: `10` and `10.0` are the same
//! `int32`. The two SDK clients send integers; a protobuf parser also
//! accepts the double.

use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::error::{internal, invalid};
use crate::rpc::RpcError;

/// The names of `TaskState` in `a2a.proto`.
const TASK_STATES: [&str; 9] = [
    "TASK_STATE_UNSPECIFIED",
    "TASK_STATE_SUBMITTED",
    "TASK_STATE_WORKING",
    "TASK_STATE_COMPLETED",
    "TASK_STATE_FAILED",
    "TASK_STATE_CANCELED",
    "TASK_STATE_INPUT_REQUIRED",
    "TASK_STATE_REJECTED",
    "TASK_STATE_AUTH_REQUIRED",
];

/// The empty page, or the first filter that is wrong.
pub(super) fn list_tasks(params: &Map<String, Value>) -> Result<Box<RawValue>, RpcError> {
    let field = |name: &str| params.get(name).filter(|v| !v.is_null());
    for name in ["tenant", "contextId", "statusTimestampAfter"] {
        if field(name).is_some_and(|v| !v.is_string()) {
            return Err(invalid(name, format!("{name} must be a text")));
        }
    }
    if field("includeArtifacts").is_some_and(|v| !v.is_boolean()) {
        let why = "includeArtifacts must be true or false";
        return Err(invalid("includeArtifacts", why));
    }
    if let Some(status) = field("status")
        && !status.as_str().is_some_and(|s| TASK_STATES.contains(&s))
    {
        let why = format!("status must be one of {}", TASK_STATES.join(", "));
        return Err(invalid("status", why));
    }
    if let Some(token) = field("pageToken")
        && token.as_str() != Some("")
    {
        let why = "pageToken must be empty: this server gave no page token";
        return Err(invalid("pageToken", why));
    }
    if field("historyLength").is_some_and(|v| int(v).is_none_or(|n| n < 0)) {
        let why = "historyLength must be an integer of 0 or more";
        return Err(invalid("historyLength", why));
    }
    let size = match field("pageSize") {
        None => 50,
        Some(v) => int(v)
            .filter(|n| (1..=100).contains(n))
            .ok_or_else(|| invalid("pageSize", "pageSize must be an integer from 1 to 100"))?,
    };
    let page = json!({ "tasks": [], "nextPageToken": "", "pageSize": size, "totalSize": 0 });
    serde_json::value::to_raw_value(&page).map_err(|_| internal())
}

/// A JSON number with no fraction, in the range of `int32`.
fn int(v: &Value) -> Option<i64> {
    let n = match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            let f = n.as_f64()?;
            #[allow(clippy::cast_possible_truncation)]
            (f.fract() == 0.0 && f.abs() <= f64::from(i32::MAX)).then_some(f as i64)
        })?,
        _ => return None,
    };
    i32::try_from(n).ok().map(i64::from)
}
