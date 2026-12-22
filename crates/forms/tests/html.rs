//! The form as HTML: accessible, escaped, and without script or style.

mod support;

use forms::{Entry, Page, Refusal, STAMP_FIELD, Stamp, TRAP_FIELD};
use support::*;

fn page(stamp: &Stamp) -> Page<'_> {
    Page {
        action: "/contact",
        class_prefix: "c-",
        submit: "Send the message",
        stamp,
        turnstile_site_key: None,
    }
}

fn new_stamp() -> Stamp {
    keys()
        .stamp(&CONTACT, NOW)
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn every_field_has_a_label_type_and_lengths() {
    let stamp = new_stamp();
    let html = CONTACT.html(&page(&stamp), &Entry::new(&CONTACT));
    assert!(html.starts_with("<form method=\"post\" action=\"/contact\" class=\"c-form\""));
    for (id, control) in [
        (
            "contact-name",
            "<input type=\"text\" id=\"contact-name\" name=\"name\" class=\"c-control\" required minlength=\"2\" maxlength=\"80\" autocomplete=\"name\" value=\"\">",
        ),
        (
            "contact-email",
            "<input type=\"email\" id=\"contact-email\" name=\"email\" class=\"c-control\" required maxlength=\"254\" autocomplete=\"email\" spellcheck=\"false\" value=\"\">",
        ),
        (
            "contact-message",
            "<textarea id=\"contact-message\" name=\"message\" class=\"c-control\" required aria-describedby=\"contact-message-hint\" minlength=\"10\" maxlength=\"3000\" rows=\"8\">\n</textarea>",
        ),
    ] {
        assert!(
            html.contains(&format!("<label class=\"c-label\" for=\"{id}\">")),
            "{id}"
        );
        assert!(html.contains(control), "{control}\n{html}");
    }
    assert!(html.contains("<p class=\"c-hint\" id=\"contact-message-hint\">No links, please.</p>"));
    assert!(html.contains("Topic <span class=\"c-optional\">(optional)</span></label>"));
    assert!(html.contains(
        "<option value=\"\">Choose one</option><option value=\"help\">I need help</option>"
    ));
    assert!(html.contains("<input type=\"hidden\" name=\"page\" value=\"\">"));
    assert!(
        html.ends_with(
            "<button type=\"submit\" class=\"c-submit\">Send the message</button></form>"
        )
    );
    assert!(!html.contains("autofocus") && !html.contains("aria-invalid"));
}

#[test]
fn problems_are_tied_to_their_field_and_the_first_gets_the_focus() {
    let answer = receive(
        &post(NOW - 10, |f| {
            set(f, "email", "nope");
            set(f, "message", "short");
        }),
        NOW,
    );
    let Err(Refusal::Invalid(entry)) = answer else {
        panic!("invalid");
    };
    let stamp = new_stamp();
    let html = CONTACT.html(&page(&stamp), &entry);
    assert!(html.contains(
        "<p class=\"c-error\" id=\"contact-email-error\">Enter an email address in the form name@example.com.</p>"
    ));
    assert!(html.contains("id=\"contact-email\" name=\"email\" class=\"c-control\" required aria-describedby=\"contact-email-error\" aria-invalid=\"true\" autofocus"));
    assert!(html.contains("aria-describedby=\"contact-message-hint contact-message-error\" aria-invalid=\"true\" minlength"));
    assert_eq!(
        html.matches("autofocus").count(),
        1,
        "only the first problem"
    );
    assert!(html.contains("value=\"nope\""), "typed values stay");
}

#[test]
fn every_value_is_escaped() {
    let mut entry = Entry::new(&CONTACT);
    let nasty = "\"><script>alert('x')</script>&amp;";
    for name in ["name", "email", "message", "page", "topic"] {
        entry.set(name, nasty);
    }
    let stamp = new_stamp();
    let html = CONTACT.html(
        &Page {
            action: "/c?a=\"b\"",
            class_prefix: "\"x",
            ..page(&stamp)
        },
        &entry,
    );
    assert!(!html.contains("<script>"), "{html}");
    assert!(!html.contains("'x'"));
    assert!(html.contains("&quot;&gt;&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;&amp;amp;"));
    assert!(html.contains("action=\"/c?a=&quot;b&quot;\""));
    assert!(!html.contains("class=\"\"x"));
    // A text that starts with a line break keeps it.
    entry.set("message", "\nsecond line");
    let html = CONTACT.html(&page(&stamp), &entry);
    assert!(html.contains(">\n\nsecond line</textarea>"));
}

#[test]
fn no_script_no_style_and_the_trap_is_hidden_from_everyone() {
    let stamp = new_stamp();
    let html = CONTACT.html(&page(&stamp), &Entry::new(&CONTACT));
    for absent in ["<script", "style=", "<style", "javascript:"] {
        assert!(!html.contains(absent), "{absent}");
    }
    // No event attribute (` onclick=`, ` oninput=` ...).
    let events = html.match_indices(" on").filter(|(at, _)| {
        let rest = &html[at + 3..];
        let letters = rest.bytes().take_while(u8::is_ascii_lowercase).count();
        letters > 0 && rest[letters..].starts_with('=')
    });
    assert_eq!(events.count(), 0);
    let hidden = CONTACT.hidden_fields(&stamp, "c-");
    assert!(html.contains(&hidden));
    assert!(hidden.contains(&format!(
        "name=\"{STAMP_FIELD}\" value=\"{}\"",
        stamp.as_str()
    )));
    let trap = &hidden[hidden.find("<div").unwrap_or(0)..];
    assert!(
        trap.starts_with("<div class=\"c-trap\" hidden>"),
        "not shown, not in the tree"
    );
    for attribute in [
        format!("name=\"{TRAP_FIELD}\""),
        "tabindex=\"-1\"".into(),
        "autocomplete=\"off\"".into(),
        "data-1p-ignore".into(),
        "data-lpignore=\"true\"".into(),
        "data-bwignore".into(),
        "data-form-type=\"other\"".into(),
    ] {
        assert!(trap.contains(&attribute), "{attribute}");
    }
}

#[test]
fn the_turnstile_widget_is_there_only_with_a_site_key() {
    let stamp = new_stamp();
    let entry = Entry::new(&CONTACT);
    assert!(!CONTACT.html(&page(&stamp), &entry).contains("cf-turnstile"));
    let with = Page {
        turnstile_site_key: Some("1x00000000000000000000AA"),
        ..page(&stamp)
    };
    assert!(CONTACT.html(&with, &entry).contains(
        "<div class=\"cf-turnstile\" data-sitekey=\"1x00000000000000000000AA\" data-action=\"contact\"></div><button"
    ));
}

#[test]
fn the_problem_of_a_hidden_value_is_an_error_at_the_start_of_the_form() {
    // A hidden value is visitor input: a changed page can send anything.
    let answer = receive(
        &post(NOW - 10, |f| {
            set(f, "page", &"x".repeat(201));
            set(f, "email", "nope");
        }),
        NOW,
    );
    let Err(Refusal::Invalid(entry)) = answer else {
        panic!("invalid");
    };
    let stamp = new_stamp();
    let html = CONTACT.html(&page(&stamp), &entry);
    let error = "<p class=\"c-error\" id=\"contact-page-error\">This page sent a value that is not valid (page): Use at most 200 characters. Open the page again from its link.</p>";
    let at = html.find(error);
    let first_label = html.find("<label");
    assert!(
        matches!((at, first_label), (Some(a), Some(b)) if a < b),
        "the error comes before the fields: {html}"
    );
    assert_eq!(html.matches("autofocus").count(), 1);
    assert!(
        html.contains("id=\"contact-email\" name=\"email\" class=\"c-control\" required aria-describedby=\"contact-email-error\" aria-invalid=\"true\" autofocus"),
        "the focus goes to the first field that a person can see"
    );
}

#[test]
fn the_focus_skips_a_hidden_field_that_comes_first() {
    const ASK: forms::Form = forms::Form::new(
        "ask",
        &[
            forms::Field::hidden("from"),
            forms::Field::line("name", "Name").required(),
        ],
    );
    let stamp = keys().stamp(&ASK, NOW).unwrap_or_else(|e| panic!("{e}"));
    let typed = body(&[
        ("from", "x".repeat(201)),
        ("name", String::new()),
        (STAMP_FIELD, stamp.as_str().to_owned()),
    ]);
    let answer = ASK.receive(&keys(), &typed, NOW + 10, forms::StampPolicy::DEFAULT);
    let Ok(Err(Refusal::Invalid(entry))) = answer else {
        panic!("invalid");
    };
    let html = ASK.html(&page(&stamp), &entry);
    assert!(html.contains("id=\"ask-from-error\""));
    assert!(html.contains("name=\"name\" class=\"c-control\" required aria-describedby=\"ask-name-error\" aria-invalid=\"true\" autofocus"), "{html}");
    assert_eq!(html.matches("autofocus").count(), 1);
}
