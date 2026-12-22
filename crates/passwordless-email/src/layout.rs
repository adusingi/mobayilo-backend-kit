//! The one look of the sign-in email: text and HTML with the same content.
//! Only the proof part and the lifetime sentence differ between the email
//! with a code and the link-only email.

use crate::check::escape;
use crate::{Branding, Email};

/// What the email offers besides the link.
pub(crate) enum Proof<'a> {
    /// A checked six-digit code.
    Code(&'a str),
    /// Nothing: the email has only the link.
    LinkOnly,
}

fn expiry(seconds: u32) -> String {
    if seconds.is_multiple_of(60) {
        let minutes = seconds / 60;
        format!("{minutes} minute{}", if minutes == 1 { "" } else { "s" })
    } else {
        format!("{seconds} seconds")
    }
}

/// Builds the email from checked parts. `link` is the serialized, checked URL.
pub(crate) fn email(brand: &Branding<'_>, link: &str, seconds: u32, proof: Proof<'_>) -> Email {
    let subject = format!("Sign in to {}", brand.name);
    let accent = brand.accent;
    let expiry = expiry(seconds);
    let lifetime = match proof {
        Proof::Code(_) => format!(
            "This link and code work once, and expire within {expiry} of your request. \
             Using either one makes both unusable."
        ),
        Proof::LinkOnly => {
            format!("This link works once, and expires within {expiry} of your request.")
        }
    };
    let intro = "Use the button below to sign in. No password needed. The link opens a \
                 confirmation page; confirm there to finish signing in.";
    let ignore = "If you did not ask to sign in, you can ignore this email.";
    let fallback = "If the button does not work, copy this link into your browser:";
    let only = "This email has only a sign-in link.";
    let (text_proof, html_proof) = match proof {
        Proof::Code(code) => (
            format!("Or enter this verification code:\n{code}\n\n"),
            format!(
                "<p style=\"margin:0 0 8px;line-height:1.6\">Or enter this verification code:</p>\n\
                 <p data-verification-code style=\"font-size:28px;font-weight:bold;\
                 letter-spacing:5px;margin:0 0 24px;font-family:Menlo,Consolas,monospace\">{}</p>\n",
                escape(code)
            ),
        ),
        Proof::LinkOnly => (
            format!("{only}\n\n"),
            format!("<p data-link-only style=\"margin:0 0 24px;line-height:1.6\">{only}</p>\n"),
        ),
    };
    let text = format!(
        "{subject}\n\n{intro}\n\n{text_proof}{fallback}\n{link}\n\n{lifetime}\n\n{ignore}\n"
    );
    let title = escape(&subject);
    let link = escape(link);
    let muted = "color:#53657c;line-height:1.6;margin:0 0 12px";
    let wrap = "overflow-wrap:anywhere;word-break:break-all";
    let html = format!(
        "<!doctype html>\n\
         <html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title></head>\n\
         <body style=\"margin:0;padding:16px;background:#eef5fb;color:#142139;\
         font-family:Arial,Helvetica,sans-serif\">\n\
         <main style=\"box-sizing:border-box;max-width:560px;margin:0 auto;\
         padding:28px 20px;background:#ffffff;border:1px solid #e2edf6;border-radius:24px\">\n\
         <h1 style=\"margin:0 0 20px;font-size:26px;line-height:1.2\">{title}</h1>\n\
         <p style=\"margin:0 0 16px;line-height:1.6\">{intro}</p>\n\
         <p style=\"margin:24px 0 28px\"><a data-sign-in-button href=\"{link}\" \
         style=\"display:inline-block;padding:16px 28px;background:#{accent};color:#ffffff;\
         border-radius:999px;font-weight:bold;text-decoration:none\">Sign in</a></p>\n\
         {html_proof}\
         <p style=\"{muted}\">{lifetime}</p>\n\
         <p style=\"{muted}\">{ignore}</p>\n\
         <p style=\"{muted}\">{fallback}</p>\n\
         <p style=\"margin:0;line-height:1.6;{wrap}\"><a data-sign-in-fallback href=\"{link}\" \
         style=\"color:#{accent};{wrap}\">{link}</a></p>\n\
         </main></body></html>\n"
    );
    Email {
        subject,
        text,
        html,
    }
}
