//! Small JSON field readers that map a missing or wrong field to an error.

use crate::{Error, identifier};
use serde_json::Value;

pub(crate) fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::Envelope)
}

pub(crate) fn number(value: &Value, key: &str) -> Result<i64, Error> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or(Error::Envelope)
}

pub(crate) fn required_id(value: &Value, key: &str) -> Result<String, Error> {
    optional_id(value.get(key))?.ok_or(Error::Identity)
}

pub(crate) fn optional_id(value: Option<&Value>) -> Result<Option<String>, Error> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let id = value
        .as_str()
        .or_else(|| value.get("id").and_then(Value::as_str))
        .ok_or(Error::Identity)?;
    if !identifier(id) {
        return Err(Error::Identity);
    }
    Ok(Some(id.into()))
}
