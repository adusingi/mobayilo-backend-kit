//! The HTML of the newsletter: the form page, and the pages of the two
//! links (confirm and unsubscribe). A link page has
//! `<meta name="referrer" content="no-referrer">`, the same value as its
//! header, and its button is `<form method="post">` without `action`, so
//! the token stays in the URL and never goes into a field (newsletter
//! README, steps 6 and 9).

use crate::pages::{escape, layout_with};

/// The referrer policy of the newsletter form page (a normal page).
const FORM_PAGE: &str = "strict-origin";
/// The referrer policy of a link page: the token is in its URL.
const LINK_PAGE: &str = "no-referrer";

/// The subscribe page: a short text, an optional status text, and the
/// form. `form` is the HTML of `forms::Form::html`, which escapes every
/// value itself.
pub fn form(brand: &str, status: Option<&str>, form: &str) -> String {
    let status = status.map_or(String::new(), |text| {
        format!("<p class=\"status\" role=\"status\">{}</p>", escape(text))
    });
    let body = format!(
        "<p>Get the news of {} by email. We first send you an email to confirm \
         your address.</p>{status}{form}<p class=\"note\"><a href=\"/\">Home</a></p>",
        escape(brand)
    );
    layout_with(brand, "Newsletter", &body, "", FORM_PAGE)
}

/// The answer after a subscribe that was saved (every case but a storage
/// failure): `newsletter::SUBSCRIBE_ANSWER`, and the validity of the link.
pub fn answered(brand: &str, valid_days: u32) -> String {
    let body = format!(
        "<p>{}</p><p class=\"note\">The link in the email works for {valid_days} days. \
         Nothing arrived? Look in your spam folder.</p><p><a href=\"/\">Home</a></p>",
        escape(newsletter::SUBSCRIBE_ANSWER)
    );
    layout_with(brand, "Check your email", &body, "", FORM_PAGE)
}

/// The confirm page (`GET`): one button; opening the page changes nothing.
pub fn confirm(brand: &str) -> String {
    let body = "<p>Confirm that you want to get the newsletter at this address.</p>\
        <form method=\"post\"><button type=\"submit\">Confirm my subscription</button></form>\
        <p class=\"note\">If you did not ask for this, close this page.</p>";
    layout_with(brand, "Confirm your subscription", body, "", LINK_PAGE)
}

/// The unsubscribe page (`GET`): one button; opening the page changes
/// nothing.
pub fn unsubscribe(brand: &str) -> String {
    let body = "<p>Do you want to stop getting the newsletter at this address?</p>\
        <form method=\"post\"><button type=\"submit\">Unsubscribe</button></form>";
    layout_with(brand, "Unsubscribe", body, "", LINK_PAGE)
}

/// A link page with one plain text and a link home.
pub fn link_notice(brand: &str, title: &str, message: &str) -> String {
    let body = format!("<p>{}</p><p><a href=\"/\">Home</a></p>", escape(message));
    layout_with(brand, title, &body, "", LINK_PAGE)
}
