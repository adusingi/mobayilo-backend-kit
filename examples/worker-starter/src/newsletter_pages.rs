//! The HTML of the newsletter: the subscribe page, its answer, and the
//! pages of the two links (confirm and unsubscribe). Every page has the
//! frame of `pages::layout`, so its `<meta name="referrer">` is
//! `strict-origin`, as its header. The unsubscribe button is
//! `<form method="post">` without `action`, so the token stays in the URL
//! and never goes into a field (newsletter README, step 9).

use crate::pages::{escape, layout};

/// An optional status text, as on the contact page.
fn status_html(status: Option<&str>) -> String {
    status.map_or(String::new(), |text| {
        format!("<p class=\"status\" role=\"status\">{}</p>", escape(text))
    })
}

/// The subscribe page: a short text, an optional status text, and the
/// form. `form` is the HTML of `forms::Form::html`, which escapes every
/// value itself.
pub fn form(brand: &str, status: Option<&str>, form: &str) -> String {
    let body = format!(
        "<p>Get the news of {} by email. We first send you an email to confirm \
         your address.</p>{}{form}<p class=\"note\"><a href=\"/\">Home</a></p>",
        escape(brand),
        status_html(status)
    );
    layout(brand, "Newsletter", &body, "")
}

/// The answer after a subscribe that was saved (every case but a storage
/// failure): `newsletter::SUBSCRIBE_ANSWER`, and the validity of the link.
pub fn answered(brand: &str, valid_days: u32) -> String {
    let body = format!(
        "<p>{}</p><p class=\"note\">The link in the email works for {valid_days} days. \
         Nothing arrived? Look in your spam folder.</p><p><a href=\"/\">Home</a></p>",
        escape(newsletter::SUBSCRIBE_ANSWER)
    );
    layout(brand, "Check your email", &body, "")
}

/// The confirm page (`GET`, or the `POST` again after a problem): the
/// consent sentence, the form of the name with its button, and what to do
/// if the person did not ask for this.
pub fn confirm(brand: &str, status: Option<&str>, consent: &str, form: &str) -> String {
    let body = format!(
        "<p>One more step to get the newsletter of {}.</p>{}\
         <p class=\"consent\">By confirming, you say: {}</p>{form}\
         <p class=\"note\">If you did not ask for this, close this page.</p>",
        escape(brand),
        status_html(status),
        escape(consent)
    );
    layout(brand, "Confirm your subscription", &body, "")
}

/// The unsubscribe page (`GET`): one button; opening the page changes
/// nothing.
pub fn unsubscribe(brand: &str) -> String {
    let body = "<p>Do you want to stop getting the newsletter at this address?</p>\
        <form method=\"post\"><button type=\"submit\">Unsubscribe</button></form>";
    layout(brand, "Unsubscribe", body, "")
}

/// A link page with one plain text, an optional link (`href`, text), and
/// a link home.
pub fn link_notice(brand: &str, title: &str, message: &str, link: Option<(&str, &str)>) -> String {
    let link = link.map_or(String::new(), |(href, text)| {
        format!("<p><a href=\"{}\">{}</a></p>", escape(href), escape(text))
    });
    let body = format!(
        "<p>{}</p>{link}<p><a href=\"/\">Home</a></p>",
        escape(message)
    );
    layout(brand, title, &body, "")
}
