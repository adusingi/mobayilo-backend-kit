//! The confirmation email: subject, text and HTML, in simple English or in
//! the texts of the app. The rules for the brand and the URLs are the ones
//! of `passwordless-email`; the rule for display text is the one of
//! `mail-delivery` ([`mail_delivery::is_display_text`]).

mod layout;

use crate::link::{page_url, with_token};
use crate::sql::ConfirmPolicy;
use crate::{ConfirmToken, Error};
use url::Url;

/// Longest brand name, in bytes.
const MAX_BRAND_BYTES: usize = 80;
/// Longest text of [`Texts`] after its placeholders are filled, in bytes.
const MAX_TEXT_BYTES: usize = 600;

/// The rendered confirmation email. The text and the HTML hold the
/// confirmation link, a bearer secret: the type deliberately does not
/// implement `Debug`.
pub struct Email {
    /// The subject; plain text, not escaped.
    pub subject: String,
    /// The plain-text body, with the same content as `html`.
    pub text: String,
    /// The HTML body. All input in it is escaped; it has no script, image,
    /// remote resource or tracking.
    pub html: String,
}

/// The brand of the email; the app decides which brand it trusts.
pub struct Branding<'a> {
    /// The product name. Not empty, at most 80 bytes, and the rule for
    /// display text of `mail-delivery`.
    pub name: &'a str,
    /// Six hexadecimal digits, without a leading `#`.
    pub accent: &'a str,
}

/// The texts of the email, for another language. `{brand}` in `subject`,
/// `intro` and `agreement` becomes the brand name; `{days}` in `validity` becomes the
/// validity in days. After that, each text is not empty, at most 600 bytes,
/// and passes the rule for display text of `mail-delivery` (one paragraph,
/// no line break).
#[derive(Clone, Copy, Debug)]
pub struct Texts<'a> {
    /// The language of the texts for `<html lang>`: 1 to 35 bytes of
    /// `[A-Za-z0-9-]`, for example `fr`.
    pub lang: &'a str,
    /// The subject and the heading.
    pub subject: &'a str,
    /// The first paragraph: who asked, and what the button does.
    pub intro: &'a str,
    /// One plain sentence: what the person agrees to when they confirm.
    pub agreement: &'a str,
    /// The label of the button.
    pub button: &'a str,
    /// The sentence before the link as text.
    pub fallback: &'a str,
    /// The validity of the link.
    pub validity: &'a str,
    /// The sentence for a person who did not ask.
    pub ignore: &'a str,
}

/// The English texts, in simple English.
pub const ENGLISH: Texts<'static> = Texts {
    lang: "en",
    subject: "Confirm your subscription to {brand}",
    intro: "Someone asked to add this email address to the newsletter of {brand}. \
            To confirm, use the button below. It opens a page; confirm there.",
    agreement: "If you confirm, you agree to get the newsletter of {brand} by email, \
                and you can unsubscribe at any time with the link in each newsletter.",
    button: "Confirm",
    fallback: "If the button does not work, copy this link into your browser:",
    validity: "This link works for {days} days.",
    ignore: "If you did not ask for this, ignore this email.",
};

/// The input of [`confirmation_email`]. It holds the token: deliberately
/// not `Debug`.
pub struct Confirmation<'a> {
    /// The brand shown in the email.
    pub brand: Branding<'a>,
    /// The trusted configured origin of the app, for example
    /// `https://example.com`; never taken from a `Host` header.
    pub origin: &'a str,
    /// The confirm page: HTTPS on `origin`, without query or fragment. The
    /// link is `<page_url>?t=<token>`.
    pub page_url: &'a str,
    /// The token of [`crate::sql::SubscribeDecision::SendConfirmation`].
    pub token: &'a ConfirmToken,
    /// The validity of the link, as in [`crate::sql::confirm`].
    pub policy: ConfirmPolicy,
    /// [`ENGLISH`] or the texts of the app.
    pub texts: &'a Texts<'a>,
}

/// The filled and checked texts, for the layout.
pub(crate) struct Filled {
    pub(crate) lang: String,
    pub(crate) subject: String,
    pub(crate) intro: String,
    pub(crate) agreement: String,
    pub(crate) button: String,
    pub(crate) fallback: String,
    pub(crate) validity: String,
    pub(crate) ignore: String,
}

/// Writes the confirmation email. It has no unsubscribe link: the person is
/// not on the list yet.
///
/// # Errors
///
/// [`Error::InvalidEmailInput`] when the brand, a URL or a text breaks its
/// rule. The error holds no value.
pub fn confirmation_email(input: &Confirmation<'_>) -> Result<Email, Error> {
    let origin = origin(input.origin)?;
    let page = page_url(input.page_url)?;
    if page.origin() != origin.origin() || !valid_brand(&input.brand) {
        return Err(Error::InvalidEmailInput);
    }
    let link = with_token(&page, &input.token.as_hex());
    let texts = fill(input.texts, input.brand.name, input.policy.valid_days())?;
    Ok(layout::email(&texts, input.brand.accent, &link))
}

fn origin(value: &str) -> Result<Url, Error> {
    let url = Url::parse(value).map_err(|_| Error::InvalidEmailInput)?;
    let exact = value == url.as_str() || format!("{value}/") == url.as_str();
    if !exact
        || url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::InvalidEmailInput);
    }
    Ok(url)
}

fn valid_brand(brand: &Branding<'_>) -> bool {
    !brand.name.trim().is_empty()
        && brand.name.len() <= MAX_BRAND_BYTES
        && mail_delivery::is_display_text(brand.name)
        && brand.accent.len() == 6
        && brand.accent.bytes().all(|b| b.is_ascii_hexdigit())
}

fn fill(texts: &Texts<'_>, brand: &str, days: u32) -> Result<Filled, Error> {
    let lang_ok = (1..=35).contains(&texts.lang.len())
        && texts
            .lang
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !lang_ok {
        return Err(Error::InvalidEmailInput);
    }
    let days = days.to_string();
    Ok(Filled {
        lang: texts.lang.to_owned(),
        subject: checked(texts.subject.replace("{brand}", brand))?,
        intro: checked(texts.intro.replace("{brand}", brand))?,
        agreement: checked(texts.agreement.replace("{brand}", brand))?,
        button: checked(texts.button.to_owned())?,
        fallback: checked(texts.fallback.to_owned())?,
        validity: checked(texts.validity.replace("{days}", &days))?,
        ignore: checked(texts.ignore.to_owned())?,
    })
}

fn checked(text: String) -> Result<String, Error> {
    let fine = !text.trim().is_empty()
        && text.len() <= MAX_TEXT_BYTES
        && mail_delivery::is_display_text(&text);
    if fine {
        Ok(text)
    } else {
        Err(Error::InvalidEmailInput)
    }
}
