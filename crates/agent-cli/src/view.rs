//! The text for people when a tool has no view of its own.

use std::collections::BTreeSet;

use cli_base::{Layout, Table, View, plain};
use serde_json::{Map, Value};

use crate::line::text;
use crate::names::dashes;
use crate::scan::Order;

/// How to show an answer.
pub(crate) struct Form<'a> {
    /// The columns of a table. Empty: every field that is not an object.
    pub columns: &'a [&'a str],
    /// The product said that the answer is a list.
    pub page: bool,
    /// The field with the value for the next page. It is not in the note.
    pub cursor: Option<&'a str>,
    /// The answer as it came, for the order of the fields.
    pub json: &'a str,
}

/// A list as a table, a list of texts as one line for each, an object as
/// `name: value` lines. The other fields of a page are a note.
pub(crate) fn generic(data: &Value, layout: &Layout, form: &Form) -> View {
    let Some(items) = list(data, form.page) else {
        return match data {
            Value::Object(fields) => {
                let mut lines = Vec::new();
                describe("", fields, &Order::read(form.json), &mut lines);
                View::new(lines.join("\n"))
            }
            data => View::new(cell(data)),
        };
    };
    let text = if items.iter().any(Value::is_object) {
        table(items, form).render(layout)
    } else {
        items.iter().map(cell).collect::<Vec<_>>().join("\n")
    };
    let mut note = format!("Shown: {}", items.len());
    for (name, value) in data.as_object().into_iter().flatten() {
        if !value.is_null() && !value.is_array() && form.cursor != Some(name) {
            let field = format!("{name}: {}", cell(value));
            note.push_str(&format!(", {}", plain::short(&field)));
        }
    }
    View::new(text).note(note)
}

/// The records of `data`: a list, or an object with one list that is a page.
/// When the product did not say that it is a `page`, the object must look like
/// one: no `id` and no object in it, and its other fields are numbers, or the
/// list holds objects.
pub(crate) fn list(data: &Value, page: bool) -> Option<&Vec<Value>> {
    let fields = match data {
        Value::Array(items) => return Some(items),
        Value::Object(fields) => fields,
        _ => return None,
    };
    let mut lists = fields.values().filter_map(Value::as_array);
    let items = lists.next().filter(|_| lists.next().is_none())?;
    let records = items.iter().any(Value::is_object);
    let mut others = fields.values();
    let like_a_page =
        !fields.contains_key("id") && others.all(|v| !v.is_object() && (records || !v.is_string()));
    (page || like_a_page).then_some(items)
}

/// The value of the field `path` (`owner.name`) in `data`.
pub(crate) fn at<'a>(data: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(data, |data, name| data.get(name))
}

fn table(items: &[Value], form: &Form) -> Table {
    let mut columns: Vec<&str> = form.columns.to_vec();
    if columns.is_empty() {
        let fields = items.iter().filter_map(Value::as_object).flatten();
        let fields = fields.filter(|(_, value)| !value.is_object());
        let names: BTreeSet<&str> = fields.map(|(name, _)| name.as_str()).collect();
        columns.extend(names);
        let order = Order::read(form.json);
        columns.sort_by_key(|name| order.place(name));
    }
    let header = |name: &&str| dashes(name).to_uppercase().replace('-', "_");
    let table = Table::new(columns.iter().map(header));
    items.iter().fold(table, |table, item| {
        // A name with a dot can also be one field of the server.
        let value = |name: &&str| item.get(*name).or_else(|| at(item, name));
        table.row(
            columns
                .iter()
                .map(|name| value(name).map_or_else(String::new, cell)),
        )
    })
}

fn describe(before: &str, fields: &Map<String, Value>, order: &Order, lines: &mut Vec<String>) {
    let mut fields: Vec<(&String, &Value)> = fields.iter().collect();
    fields.sort_by_key(|(name, _)| order.place(name));
    for (name, value) in fields {
        match value {
            Value::Object(inside) if !inside.is_empty() => {
                describe(&format!("{before}{name}."), inside, order, lines);
            }
            value => lines.push(format!("{before}{name}: {}", cell(value))),
        }
    }
}

/// A value on one line.
fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Array(items) if !items.iter().any(|i| i.is_object() || i.is_array()) => {
            items.iter().map(cell).collect::<Vec<_>>().join(", ")
        }
        value => text(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn show(data: &Value, columns: &[&str]) -> (String, Vec<String>) {
        let form = Form {
            columns,
            page: !columns.is_empty(),
            cursor: Some("next"),
            json: &data.to_string(),
        };
        let view = generic(data, &Layout { width: None }, &form);
        (view.text, view.notes)
    }

    #[test]
    fn a_page_is_a_table_and_a_note() {
        let data = json!({ "items": [
            { "id": 1, "owner": { "name": "Ana" }, "dueDate": null, "tags": ["a", "b"] },
            { "id": 2, "owner": { "name": "Bo" }, "late": true },
        ], "next": "x", "total": 7, "sort": "new", "before": null });
        let (text, notes) = show(&data, &[]);
        let want = "DUE_DATE  ID  TAGS  LATE\n          1   a, b\n          2         true";
        assert_eq!(text, want);
        assert_eq!(notes, ["Shown: 2, sort: new, total: 7"]);
        let (text, _) = show(&data, &["id", "owner.name"]);
        assert_eq!(text, "ID  OWNER_NAME\n1   Ana\n2   Bo");
    }

    #[test]
    fn a_list_of_texts_is_one_line_for_each() {
        for data in [json!({ "tags": ["a", "b"] }), json!(["a", "b"])] {
            assert_eq!(show(&data, &[]), ("a\nb".into(), vec!["Shown: 2".into()]));
        }
        let empty = json!({ "items": [], "total": 0 });
        assert_eq!(
            show(&empty, &[]),
            (String::new(), vec!["Shown: 0, total: 0".into()])
        );
    }

    #[test]
    fn a_record_is_not_a_page() {
        for (data, want) in [
            (json!({ "id": 1, "tags": ["a", "b"] }), "id: 1\ntags: a, b"),
            (json!({ "name": "x", "tags": ["a"] }), "name: x\ntags: a"),
            (
                json!({ "created": true, "item": { "id": 1, "of": { "a": null } } }),
                "created: true\nitem.id: 1\nitem.of.a: ",
            ),
            (
                json!({ "a": [{ "x": 1 }], "b": [2] }),
                "a: [{\"x\":1}]\nb: 2",
            ),
            (json!("text"), "text"),
            (json!(5), "5"),
            (json!(null), ""),
        ] {
            assert_eq!(show(&data, &[]), (want.to_owned(), vec![]), "{data}");
        }
    }
}
