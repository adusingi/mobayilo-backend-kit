//! Field checks and JSON readers shared by the modules.

use crate::{Error, MAX_EPOCH_SECONDS};
use serde_json::Value;

pub(crate) fn provider_id(value: &str) -> bool {
    stripe_protocol::identifier(value)
}

pub(crate) fn prefixed_id(value: &str, prefix: &str) -> bool {
    value.starts_with(prefix) && provider_id(value)
}

pub(crate) fn valid_time(value: i64) -> bool {
    (0..=MAX_EPOCH_SECONDS).contains(&value)
}

pub(crate) fn optional_time(value: Option<&Value>) -> Result<Option<i64>, Error> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .filter(|value| valid_time(*value))
            .map(Some)
            .ok_or(Error::InvalidProviderFact),
    }
}

pub(crate) fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::InvalidProviderFact)
}

pub(crate) fn number(value: &Value, key: &str) -> Result<i64, Error> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or(Error::InvalidProviderFact)
}

pub(crate) fn id(value: &Value, key: &str, prefix: &str) -> Result<String, Error> {
    let id = value
        .get(key)
        .and_then(|value| {
            value
                .as_str()
                .or_else(|| value.get("id").and_then(Value::as_str))
        })
        .filter(|value| prefixed_id(value, prefix))
        .ok_or(Error::InvalidProviderFact)?;
    Ok(id.into())
}
