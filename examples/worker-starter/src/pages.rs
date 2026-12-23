//! Server-rendered HTML. Every value from a request or the database is
//! escaped; no page loads a remote resource.

/// The one neutral refusal of the code and link steps (passwordless-auth
/// README): it never says why, and never shows attempts left.
pub const REFUSED: &str = "This code or link does not work. Check it, or ask for a new one.";
/// The neutral answer to every sign-in request.
pub const SENT: &str = "If the address can receive email, a sign-in email is on its way. \
Enter the code from it below, or open its link.";

/// Escapes text for element content and double-quoted attributes.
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

fn layout(brand: &str, title: &str, body: &str, script: &str) -> String {
    layout_with(brand, title, body, script, "strict-origin")
}

/// The page frame with `referrer` in `<meta name="referrer">`: it must be
/// the value of the `Referrer-Policy` header, because the `<meta>` wins in
/// the browser.
pub fn layout_with(brand: &str, title: &str, body: &str, script: &str, referrer: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"referrer\" content=\"{referrer}\">\
         <title>{title} · {brand}</title><style>\
         body{{font-family:system-ui,sans-serif;max-width:32rem;margin:3rem auto;padding:0 1rem;\
         color:#142139;line-height:1.5}}\
         input,button,select,textarea{{font:inherit;padding:.5rem .75rem}}button{{cursor:pointer}}\
         .big{{font-size:1.5rem;font-weight:600;overflow-wrap:anywhere}}\
         .note{{color:#53657c}}form{{margin:1rem 0}}[hidden]{{display:none!important}}\
         .contact-field,.news-field{{margin:0 0 1rem}}\
         .contact-label,.news-label{{display:block;font-weight:600}}\
         .contact-optional,.contact-hint,.news-optional,.news-hint{{color:#53657c;font-weight:400}}\
         .contact-hint,.news-hint{{margin:.25rem 0}}\
         .contact-error,.news-error{{color:#a3121b;font-weight:600;margin:.25rem 0}}\
         .contact-control,.news-control{{box-sizing:border-box;width:100%}}\
         .news-control[type=checkbox]{{width:1.25rem;height:1.25rem;margin:.15rem .5rem 0 0;\
         padding:0;float:left}}[type=checkbox]+.news-label{{font-weight:400;overflow:hidden}}\
         [aria-invalid=true]{{outline:2px solid #a3121b}}.status{{padding:.75rem 1rem;border-left:4px solid #1f5fbf;background:#eef3fb}}\
         </style></head>\n<body><main><h1>{title}</h1>\n{body}\n</main>{script}</body></html>\n",
        brand = escape(brand),
        title = escape(title),
        referrer = escape(referrer),
    )
}

/// The start page: the email form.
pub fn sign_in(brand: &str) -> String {
    let body = "<form method=\"post\" action=\"/sign-in\">\
        <label for=\"email\">Email address</label><br>\
        <input id=\"email\" name=\"email\" type=\"email\" autocomplete=\"email\" required> \
        <button type=\"submit\">Send me a sign-in email</button></form>\
        <p class=\"note\"><a href=\"/contact\">Contact us</a> · \
        <a href=\"/newsletter\">Newsletter</a></p>";
    layout(brand, "Sign in", body, "")
}

/// The code form, with a message above it.
pub fn code(brand: &str, message: &str) -> String {
    let body = format!(
        "<p>{}</p><form method=\"post\" action=\"/sign-in/code\">\
         <label for=\"code\">6-digit code</label><br>\
         <input id=\"code\" name=\"code\" inputmode=\"numeric\" autocomplete=\"one-time-code\" \
         pattern=\"[0-9]{{6}}\" maxlength=\"6\" required> \
         <button type=\"submit\">Sign in</button></form>\
         <p class=\"note\"><a href=\"/\">Ask for a new email</a></p>",
        escape(message)
    );
    layout(brand, "Check your email", &body, "")
}

/// The hidden fields and the principal of one confirm page.
pub struct Confirm<'a> {
    /// The address to show.
    pub principal: &'a str,
    /// Hidden field `id`.
    pub identifier: &'a str,
    /// Hidden field `token` (a bearer credential).
    pub token: &'a str,
    /// Hidden field `nonce`.
    pub nonce: &'a str,
    /// The CSP nonce of the inline script.
    pub script_nonce: &'a str,
}

/// The link confirm page (passwordless-auth README, "The confirm page"):
/// the address in large type, a button that names it, disabled until the
/// page sees a user action or has had focus for 500 ms. The script only
/// enables the button; it never submits the form.
pub fn confirm(brand: &str, page: &Confirm<'_>) -> String {
    let principal = escape(page.principal);
    let body = format!(
        "<p>You are signing in as</p><p class=\"big\">{principal}</p>\
         <form method=\"post\" action=\"/sign-in/link\">\
         <input type=\"hidden\" name=\"id\" value=\"{id}\">\
         <input type=\"hidden\" name=\"token\" value=\"{token}\">\
         <input type=\"hidden\" name=\"principal\" value=\"{principal}\">\
         <input type=\"hidden\" name=\"nonce\" value=\"{nonce}\">\
         <button id=\"confirm\" type=\"submit\" disabled>Sign in as {principal}</button></form>\
         <p class=\"note\">If you did not ask for this, close this page.</p>",
        id = escape(page.identifier),
        token = escape(page.token),
        nonce = escape(page.nonce),
    );
    let script = format!(
        "<script nonce=\"{}\">(function(){{var b=document.getElementById('confirm');\
         function on(){{b.disabled=false;}}\
         document.addEventListener('pointermove',on,{{once:true}});\
         document.addEventListener('keydown',on,{{once:true}});\
         function later(){{setTimeout(on,500);}}\
         if(document.hasFocus()){{later();}}else{{window.addEventListener('focus',later,{{once:true}});}}\
         }})();</script>",
        escape(page.script_nonce)
    );
    layout(brand, "Confirm sign-in", &body, &script)
}

/// The same page for every link that does not open (used, expired,
/// superseded, attempts used up, wrong token, malformed).
pub fn link_gone(brand: &str) -> String {
    let body = "<p>This link no longer works. Ask for a new one.</p>\
        <p><a href=\"/\">Sign in</a></p>";
    layout(brand, "Link not valid", body, "")
}

/// A neutral refusal with a way back.
pub fn refused(brand: &str) -> String {
    let body = format!("<p>{REFUSED}</p><p><a href=\"/\">Ask for a new email</a></p>");
    layout(brand, "Sign-in refused", &body, "")
}

/// The protected page, with the two sign-out forms and their CSRF state.
pub fn account(brand: &str, principal: &str, csrf: &str) -> String {
    let csrf = escape(csrf);
    let body = format!(
        "<p>You are signed in as</p><p class=\"big\">{}</p>\
         <form method=\"post\" action=\"/sign-out\">\
         <input type=\"hidden\" name=\"csrf\" value=\"{csrf}\">\
         <button type=\"submit\">Sign out</button></form>\
         <form method=\"post\" action=\"/sign-out/everywhere\">\
         <input type=\"hidden\" name=\"csrf\" value=\"{csrf}\">\
         <button type=\"submit\">Sign out everywhere</button></form>",
        escape(principal)
    );
    layout(brand, "Your account", &body, "")
}

/// The contact page: an optional status text above the form. `form` is
/// the HTML of `forms::Form::html`, which escapes every value itself.
pub fn contact(brand: &str, status: Option<&str>, form: &str) -> String {
    let status = status.map_or(String::new(), |text| {
        format!("<p class=\"status\" role=\"status\">{}</p>", escape(text))
    });
    let body = format!("{status}{form}<p class=\"note\"><a href=\"/\">Home</a></p>");
    layout(brand, "Contact us", &body, "")
}

/// A short page with one message and a link home.
pub fn notice(brand: &str, title: &str, message: &str) -> String {
    let body = format!("<p>{}</p><p><a href=\"/\">Home</a></p>", escape(message));
    layout(brand, title, &body, "")
}
