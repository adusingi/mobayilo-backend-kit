//! The one look of the confirmation email: text and HTML with the same
//! content, in the style of the sign-in email of `passwordless-email`.

use super::{Email, Filled};

/// Escapes text for HTML element content and double-quoted attributes.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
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

/// Builds the email from checked parts. `link` is the checked link.
pub(crate) fn email(texts: &Filled, accent: &str, link: &str) -> Email {
    let Filled {
        lang,
        subject,
        intro,
        agreement,
        button,
        fallback,
        validity,
        ignore,
    } = texts;
    let text = format!(
        "{subject}\n\n{intro}\n\n{agreement}\n\n{fallback}\n{link}\n\n{validity}\n\n{ignore}\n"
    );
    let agreement = escape(agreement);
    let (title, intro, button) = (escape(subject), escape(intro), escape(button));
    let (fallback, validity, ignore) = (escape(fallback), escape(validity), escape(ignore));
    let (lang, link) = (escape(lang), escape(link));
    let muted = "color:#53657c;line-height:1.6;margin:0 0 12px";
    let wrap = "overflow-wrap:anywhere;word-break:break-all";
    let html = format!(
        "<!doctype html>\n\
         <html lang=\"{lang}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title></head>\n\
         <body style=\"margin:0;padding:16px;background:#eef5fb;color:#142139;\
         font-family:Arial,Helvetica,sans-serif\">\n\
         <main style=\"box-sizing:border-box;max-width:560px;margin:0 auto;\
         padding:28px 20px;background:#ffffff;border:1px solid #e2edf6;border-radius:24px\">\n\
         <h1 style=\"margin:0 0 20px;font-size:26px;line-height:1.2\">{title}</h1>\n\
         <p style=\"margin:0 0 16px;line-height:1.6\">{intro}</p>\n\
         <p style=\"margin:0 0 16px;line-height:1.6\">{agreement}</p>\n\
         <p style=\"margin:24px 0 28px\"><a data-confirm-button href=\"{link}\" \
         style=\"display:inline-block;padding:16px 28px;background:#{accent};color:#ffffff;\
         border-radius:999px;font-weight:bold;text-decoration:none\">{button}</a></p>\n\
         <p style=\"{muted}\">{validity}</p>\n\
         <p style=\"{muted}\">{ignore}</p>\n\
         <p style=\"{muted}\">{fallback}</p>\n\
         <p style=\"margin:0;line-height:1.6;{wrap}\"><a data-confirm-fallback href=\"{link}\" \
         style=\"color:#{accent};{wrap}\">{link}</a></p>\n\
         </main></body></html>\n"
    );
    Email {
        subject: subject.clone(),
        text,
        html,
    }
}
