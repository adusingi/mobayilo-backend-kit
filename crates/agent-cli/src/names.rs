//! Names: of a field on the command line, and of a command in the help.

/// `due_date` and `dueDate` as `due-date`.
pub(crate) fn dashes(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        out.push(match c {
            '_' | '.' | ' ' => '-',
            c => c.to_ascii_lowercase(),
        });
    }
    out
}

/// `text` on one line.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The place of the field `name` in the JSON text `json`, for the order of
/// the author: the parser sorts the fields by name.
pub(crate) fn place(json: &str, name: &str) -> usize {
    let name = format!("{}:", serde_json::Value::from(name));
    json.find(&name).unwrap_or(usize::MAX)
}

/// The command of each tool, to write the help with the names that a person
/// can type.
pub(crate) struct Names(pub Vec<(&'static str, String)>);

impl Names {
    /// `text` on one line, with the command in the place of each tool name. A
    /// name that is also a normal word (`search`) counts only between
    /// backticks.
    pub(crate) fn replace(&self, text: &str) -> String {
        let text = one_line(text);
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(start) = rest.find(is_name) {
            let (before, from) = rest.split_at(start);
            let (name, after) = from.split_at(from.find(|c| !is_name(c)).unwrap_or(from.len()));
            out.push_str(before);
            let quoted = before.ends_with('`') && after.starts_with('`');
            let tool = self.0.iter().find(|(tool, _)| *tool == name);
            out.push_str(match tool {
                Some((_, command)) if quoted || name.contains('_') => command,
                _ => name,
            });
            rest = after;
        }
        out + rest
    }
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_has_dashes() {
        for (name, want) in [
            ("due_date", "due-date"),
            ("categorySlug", "category-slug"),
            ("Title", "title"),
            ("q", "q"),
        ] {
            assert_eq!(dashes(name), want);
        }
    }

    #[test]
    fn only_a_whole_tool_name_is_replaced() {
        let names = Names(vec![
            ("get_item", "files items get".to_owned()),
            ("search", "files find".to_owned()),
        ]);
        assert_eq!(
            names.replace("Use get_item, not\n  get_items or my_get_item (get_item)."),
            "Use files items get, not get_items or my_get_item (files items get)."
        );
        assert_eq!(
            names.replace("`search` can search"),
            "`files find` can search"
        );
    }
}
