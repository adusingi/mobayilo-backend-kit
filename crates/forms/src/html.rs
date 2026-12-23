//! The form as HTML: accessible, without JavaScript, without CSS and
//! without inline style, so a strict content security policy works. Every
//! value is escaped. The ids are `<form>-<field>`, with `-hint` and
//! `-error` for the texts that `aria-describedby` names.

use crate::definition::{CHECKBOX_VALUE, Field, Kind};
use crate::entry::Entry;
use crate::{Form, STAMP_FIELD, Stamp, TRAP_FIELD};

/// What the page gives to [`Form::html`] besides the form.
#[derive(Clone, Copy)]
pub struct Page<'a> {
    /// The `action` of the form, for example `/contact`.
    pub action: &'a str,
    /// The prefix of every class name, for example `contact-`: the classes
    /// are `<prefix>form`, `field`, `label`, `optional`, `hint`, `error`,
    /// `control`, `trap` and `submit`.
    pub class_prefix: &'a str,
    /// The text of the submit button.
    pub submit: &'a str,
    /// The stamp of this page: a new one for each page.
    pub stamp: &'a Stamp,
    /// The Turnstile site key, or `None` (the default) for no widget. With
    /// a key the page needs Cloudflare's script (see the README).
    pub turnstile_site_key: Option<&'a str>,
}

/// Escapes text for element content and double-quoted attribute values.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

impl Form {
    /// The whole form: each field with its label, hint and problem, the
    /// hidden fields of the crate, and the submit button. The first field
    /// with a problem gets `autofocus`, so the focus is on it without a
    /// script.
    pub fn html(&self, page: &Page<'_>, entry: &Entry) -> String {
        let p = escape(page.class_prefix);
        let mut out = format!(
            "<form method=\"post\" action=\"{}\" class=\"{p}form\" accept-charset=\"utf-8\">",
            escape(page.action)
        );
        // A problem of a hidden value has no field to show it at: it is an
        // error at the start of the form, never silent.
        for (field, problem) in entry.problems() {
            if field.kind == Kind::Hidden {
                out.push_str(&format!(
                    "<p class=\"{p}error\" id=\"{}-{}-error\">This page sent a value that \
                     is not valid ({}): {} Open the page again from its link.</p>",
                    self.name(),
                    field.name,
                    field.name,
                    escape(&problem.text())
                ));
            }
        }
        let first_problem = entry
            .problems()
            .find(|(field, _)| field.kind != Kind::Hidden)
            .map(|(field, _)| field.name);
        for field in self.fields() {
            let value = entry.value(field.name).unwrap_or("");
            let problem = entry.problem(field.name).map(|problem| problem.text());
            let focus = first_problem == Some(field.name);
            out.push_str(&self.field_html(field, &p, value, problem.as_deref(), focus));
        }
        out.push_str(&self.hidden_fields(page.stamp, page.class_prefix));
        if let Some(key) = page.turnstile_site_key {
            out.push_str(&format!(
                "<div class=\"cf-turnstile\" data-sitekey=\"{}\" data-action=\"{}\"></div>",
                escape(key),
                self.name()
            ));
        }
        out.push_str(&format!(
            "<button type=\"submit\" class=\"{p}submit\">{}</button></form>",
            escape(page.submit)
        ));
        out
    }

    /// Only the hidden fields of the crate, for an app that writes its own
    /// HTML: the stamp, and the trap field in an element with the `hidden`
    /// attribute (not shown, not reached with the keyboard, not in the
    /// accessibility tree). Do not give the trap a CSS rule that shows it.
    pub fn hidden_fields(&self, stamp: &Stamp, class_prefix: &str) -> String {
        let id = format!("{}-{TRAP_FIELD}", self.name());
        format!(
            "<input type=\"hidden\" name=\"{STAMP_FIELD}\" value=\"{}\">\
             <div class=\"{}trap\" hidden><label for=\"{id}\">Leave this field empty</label>\
             <input type=\"text\" id=\"{id}\" name=\"{TRAP_FIELD}\" value=\"\" tabindex=\"-1\" \
             autocomplete=\"off\" data-1p-ignore data-lpignore=\"true\" data-bwignore \
             data-form-type=\"other\"></div>",
            escape(stamp.as_str()),
            escape(class_prefix)
        )
    }

    fn field_html(
        &self,
        field: &Field,
        p: &str,
        value: &str,
        problem: Option<&str>,
        focus: bool,
    ) -> String {
        if field.kind == Kind::Hidden {
            return format!(
                "<input type=\"hidden\" name=\"{}\" value=\"{}\">",
                field.name,
                escape(value)
            );
        }
        let id = format!("{}-{}", self.name(), field.name);
        let mut label = format!(
            "<label class=\"{p}label\" for=\"{id}\">{}",
            escape(field.label)
        );
        if !field.required {
            label.push_str(&format!(" <span class=\"{p}optional\">(optional)</span>"));
        }
        label.push_str("</label>");
        let mut texts = String::new();
        let mut described = Vec::new();
        if let Some(hint) = field.hint {
            texts.push_str(&format!(
                "<p class=\"{p}hint\" id=\"{id}-hint\">{}</p>",
                escape(hint)
            ));
            described.push(format!("{id}-hint"));
        }
        if let Some(problem) = problem {
            texts.push_str(&format!(
                "<p class=\"{p}error\" id=\"{id}-error\">{}</p>",
                escape(problem)
            ));
            described.push(format!("{id}-error"));
        }
        let mut attributes = format!("id=\"{id}\" name=\"{}\" class=\"{p}control\"", field.name);
        if field.required {
            attributes.push_str(" required");
        }
        if !described.is_empty() {
            attributes.push_str(&format!(" aria-describedby=\"{}\"", described.join(" ")));
        }
        if problem.is_some() {
            attributes.push_str(" aria-invalid=\"true\"");
        }
        if focus {
            attributes.push_str(" autofocus");
        }
        let control = control(field, &attributes, value);
        // A box comes before its label, as a person expects it; the other
        // controls come after their label and its texts.
        let inner = match field.kind {
            Kind::Checkbox => [control, label, texts],
            _ => [label, texts, control],
        };
        format!("<div class=\"{p}field\">{}</div>", inner.concat())
    }
}

/// The control of `field` with `attributes` and the typed `value`.
fn control(field: &Field, attributes: &str, value: &str) -> String {
    let lengths = match field.min_chars {
        0 => format!(" maxlength=\"{}\"", field.max_chars),
        min => format!(" minlength=\"{min}\" maxlength=\"{}\"", field.max_chars),
    };
    let complete = |default: &str| {
        field
            .autocomplete
            .or(Some(default).filter(|d| !d.is_empty()))
            .map_or(String::new(), |token| format!(" autocomplete=\"{token}\""))
    };
    match field.kind {
        Kind::Line => format!(
            "<input type=\"text\" {attributes}{lengths}{} value=\"{}\">",
            complete(""),
            escape(value)
        ),
        Kind::Email => format!(
            "<input type=\"email\" {attributes}{lengths}{} spellcheck=\"false\" value=\"{}\">",
            complete("email"),
            escape(value)
        ),
        // The new line after the tag keeps a value that starts with a line
        // break: the HTML parser drops the first one.
        Kind::Text => format!(
            "<textarea {attributes}{lengths}{} rows=\"8\">\n{}</textarea>",
            complete(""),
            escape(value)
        ),
        Kind::Choice(choices) => {
            let mut out = format!(
                "<select {attributes}{}><option value=\"\">Choose one</option>",
                complete("")
            );
            for choice in choices {
                let selected = if choice.value == value {
                    " selected"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "<option value=\"{}\"{selected}>{}</option>",
                    escape(choice.value),
                    escape(choice.label)
                ));
            }
            out.push_str("</select>");
            out
        }
        // Checked only when the person sent the one value of the crate: a
        // new entry is empty, so a new page never has a checked box.
        Kind::Checkbox => format!(
            "<input type=\"checkbox\" {attributes} value=\"{CHECKBOX_VALUE}\"{}>",
            if value == CHECKBOX_VALUE {
                " checked"
            } else {
                ""
            }
        ),
        Kind::Hidden => String::new(),
    }
}
