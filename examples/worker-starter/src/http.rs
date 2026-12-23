//! Request reading and response building: raw method, cookies, small
//! forms, and the security headers of every page.

use worker::{Headers, Request, Response, Result};

/// The signed-in session cookie. `__Host-`: `Secure`, `Path=/`, no `Domain`.
pub const SESSION_COOKIE: &str = "__Host-session";
/// The largest email or code form this Worker reads.
const MAX_FORM_BYTES: usize = 4 * 1024;

/// The method exactly as the client sent it. `worker::Request::method()`
/// maps an unknown method to `GET`, so it is not the real method.
pub fn method(req: &Request) -> String {
    req.inner().method()
}

/// One request header.
pub fn header(req: &Request, name: &str) -> Option<String> {
    req.headers().get(name).ok().flatten()
}

/// The value of cookie `name` in the `Cookie` header, if it is there once.
pub fn cookie(req: &Request, name: &str) -> Option<String> {
    let header = header(req, "cookie")?;
    let mut found = header.split(';').filter_map(|pair| {
        let (key, value) = pair.trim().split_once('=')?;
        (key == name).then(|| value.to_owned())
    });
    let value = found.next()?;
    found.next().is_none().then_some(value)
}

/// Whether a form `POST` comes from this site (passwordless-auth
/// `request_is_same_origin`, with the browser's own headers).
pub fn same_origin(req: &Request, own_origin: &str) -> bool {
    passwordless_auth::request_is_same_origin(
        header(req, "sec-fetch-site").as_deref(),
        header(req, "origin").as_deref(),
        own_origin,
    )
}

/// Whether the declared body is at most `limit` bytes. A request without
/// `Content-Length` is refused: every browser sends it with a form.
pub fn body_fits(req: &Request, limit: usize) -> bool {
    header(req, "content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|length| length <= limit)
}

/// Reads the urlencoded fields `names` of a small form, each exactly once.
pub async fn form<const N: usize>(req: &mut Request, names: [&str; N]) -> Option<[String; N]> {
    if !body_fits(req, MAX_FORM_BYTES) {
        return None;
    }
    let body = req.text().await.ok()?;
    let mut values: [Option<String>; N] = std::array::from_fn(|_| None);
    for pair in body.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = decode(key)?;
        let Some(index) = names.iter().position(|name| *name == key) else {
            continue;
        };
        if values[index].replace(decode(value)?).is_some() {
            return None;
        }
    }
    let mut out = values.into_iter();
    Some(std::array::from_fn(|_| {
        out.next().flatten().unwrap_or_default()
    }))
}

/// Decodes one `application/x-www-form-urlencoded` value.
fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut input = text.bytes();
    while let Some(byte) = input.next() {
        match byte {
            b'+' => bytes.push(b' '),
            b'%' => {
                let pair = [input.next()?, input.next()?];
                if !pair.iter().all(u8::is_ascii_hexdigit) {
                    return None;
                }
                bytes.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
            }
            other => bytes.push(other),
        }
    }
    String::from_utf8(bytes).ok()
}

/// A page with the headers that every response of this Worker carries.
/// `script_nonce` allows one inline script (the confirm page only).
///
/// `Referrer-Policy: strict-origin`: a `Referer` holds only the origin
/// (never the link token of the confirm page), and a browser still sends
/// `Origin` on a form `POST`. `no-referrer` makes Chromium send
/// `Origin: null`, and `request_is_same_origin` then refuses every form.
pub fn page(status: u16, html: String, script_nonce: Option<&str>) -> Result<Response> {
    with_headers(status, html, script_nonce, "strict-origin")
}

/// A page of a newsletter link (the confirm and the unsubscribe pages):
/// the token is in the URL, so `Referrer-Policy: no-referrer` (newsletter
/// README, step 6), and `X-Robots-Tag: noindex`, as a search engine must
/// not keep a link. A form `POST` from such a page carries `Origin: null`:
/// see [`same_origin_without_referrer`].
pub fn link_page(status: u16, html: String) -> Result<Response> {
    let mut response = with_headers(status, html, None, "no-referrer")?;
    response.headers_mut().set("x-robots-tag", "noindex")?;
    Ok(response)
}

fn with_headers(
    status: u16,
    html: String,
    script_nonce: Option<&str>,
    referrer: &str,
) -> Result<Response> {
    let script = script_nonce.map_or(String::new(), |n| format!(" script-src 'nonce-{n}';"));
    let csp = format!(
        "default-src 'none'; style-src 'unsafe-inline';{script} form-action 'self'; \
         base-uri 'none'; frame-ancestors 'none'"
    );
    let headers = Headers::new();
    headers.set("content-type", "text/html; charset=utf-8")?;
    headers.set("content-security-policy", &csp)?;
    headers.set("referrer-policy", referrer)?;
    headers.set("cache-control", "no-store")?;
    headers.set("x-content-type-options", "nosniff")?;
    Ok(Response::from_html(html)?
        .with_status(status)
        .with_headers(headers))
}

/// [`same_origin`] for the `POST` of a page of [`link_page`]. A browser
/// sends `Origin: null` there (the Fetch standard, "serialize a request
/// origin": `no-referrer` gives `null`), so `null` counts as no `Origin`
/// only together with `Sec-Fetch-Site: same-origin`, a header that no page
/// can set. A cross-site `POST` still has `Sec-Fetch-Site: cross-site`.
pub fn same_origin_without_referrer(req: &Request, own_origin: &str) -> bool {
    let site = header(req, "sec-fetch-site");
    let origin = header(req, "origin")
        .filter(|origin| !(origin == "null" && site.as_deref() == Some("same-origin")));
    passwordless_auth::request_is_same_origin(site.as_deref(), origin.as_deref(), own_origin)
}

/// A `303 See Other` to a path of this site, with the same headers.
pub fn redirect(location: &str) -> Result<Response> {
    let mut response = page(303, String::new(), None)?;
    response.headers_mut().set("location", location)?;
    Ok(response)
}

/// Adds `Set-Cookie` values to a response.
pub fn with_cookies(mut response: Response, cookies: &[String]) -> Result<Response> {
    for value in cookies {
        response.headers_mut().append("set-cookie", value)?;
    }
    Ok(response)
}
