//! What a JSON parser does not tell: the order of the names in an object, and
//! the numbers as they were written.

use std::collections::HashMap;

use cli_base::plain;
use serde_json::{Number, Value};

/// The names and the numbers of valid JSON text, in its order.
struct Scan<'a> {
    /// With their quotes.
    names: Vec<&'a str>,
    numbers: Vec<&'a str>,
}

fn scan(json: &str) -> Scan<'_> {
    let mut found = Scan {
        names: Vec::new(),
        numbers: Vec::new(),
    };
    let bytes = json.as_bytes();
    let mut text = "";
    let mut i = 0;
    while let Some(byte) = bytes.get(i) {
        let start = i;
        i += 1;
        match byte {
            b'"' => {
                while bytes.get(i).is_some_and(|b| *b != b'"') {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                text = json.get(start..i).unwrap_or_default();
            }
            b':' => found.names.push(text),
            b'-' | b'0'..=b'9' => {
                let more = |b: &u8| b.is_ascii_digit() || b"+-.eE".contains(b);
                while bytes.get(i).is_some_and(more) {
                    i += 1;
                }
                found.numbers.push(&json[start..i]);
            }
            _ => {}
        }
    }
    found
}

/// The order of the fields in an answer or an example, for the order of the
/// author: the parser sorts them by name. The text is read one time.
pub(crate) struct Order(HashMap<String, usize>);

impl Order {
    pub(crate) fn read(json: &str) -> Self {
        let mut places = HashMap::new();
        for (place, name) in scan(json).names.into_iter().enumerate() {
            let name: String = serde_json::from_str(name).unwrap_or_default();
            // A view gets plain names.
            places.entry(plain::line(&name)).or_insert(place);
        }
        Self(places)
    }

    /// The first place of the field `name`; a field that is not there is last.
    pub(crate) fn place(&self, name: &str) -> usize {
        self.0.get(name).copied().unwrap_or(usize::MAX)
    }
}

/// `text` as JSON, when nothing of it is lost: a number keeps about 17 digits,
/// and an object keeps one value for each name.
pub(crate) fn exact(text: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("is not valid JSON: {e}"))?;
    let found = scan(text);
    if let Some(number) = found.numbers.into_iter().find(|n| !is_kept(n)) {
        return Err(format!(
            "has the number {number}, which would be sent as another number. Write it as a text, \
             in quotes, if the server takes that"
        ));
    }
    if found.names.len() > count(&value) {
        return Err("has an object with the same name two times".to_owned());
    }
    Ok(value)
}

/// The number of names in all objects of `value`.
fn count(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.iter().map(count).sum(),
        Value::Object(map) => map.len() + map.values().map(count).sum::<usize>(),
        _ => 0,
    }
}

fn is_kept(number: &str) -> bool {
    serde_json::from_str::<Number>(number).is_ok_and(|read| is_same(&read.to_string(), number))
}

/// Two texts of the same number.
pub(crate) fn is_same(one: &str, other: &str) -> bool {
    decimal(one) == decimal(other)
}

/// The digits without zeros at the ends, and the power of ten: `1.50` and
/// `15e-1` are the same number. Zero has no digits.
fn decimal(number: &str) -> (bool, String, i64) {
    let (number, power) = number.split_once(['e', 'E']).unwrap_or((number, "0"));
    let (whole, part) = number.split_once('.').unwrap_or((number, ""));
    let digits = format!("{}{part}", whole.trim_start_matches('-'));
    let short = digits.trim_end_matches('0');
    if short.is_empty() {
        return (false, String::new(), 0);
    }
    let power = power.parse().unwrap_or(i64::MAX);
    let moved = (digits.len() - short.len()) as i64 - part.len() as i64;
    (
        whole.starts_with('-'),
        short.trim_start_matches('0').to_owned(),
        moved.saturating_add(power),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_is_the_one_of_the_text() {
        let order = Order::read(r#"{"z": "a\": 1", "b\\": [{"c": ":"}], "\u0061" : -1.5e3}"#);
        let mut names = ["a", "b\\", "c", "none", "z"];
        names.sort_by_key(|name| order.place(name));
        assert_eq!(names, ["z", "b\\", "c", "a", "none"]);
    }

    #[test]
    fn two_forms_of_one_number_are_the_same() {
        for (one, other) in [
            ("1.50", "15e-1"),
            ("-0", "0.00"),
            ("1e3", "1000"),
            ("100", "1E+2"),
            ("0.001", "1e-3"),
        ] {
            assert_eq!(decimal(one), decimal(other), "{one} {other}");
        }
        for (one, other) in [("1", "-1"), ("1", "10"), ("12", "13")] {
            assert_ne!(decimal(one), decimal(other), "{one} {other}");
        }
    }
}
