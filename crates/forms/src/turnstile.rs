//! Cloudflare Turnstile, optional and off by default: the Siteverify
//! request and the reading of its answer. The crate sends nothing; the app
//! sends the request with its own `fetch` and passes the answer back.
//!
//! Facts from Cloudflare's documentation ("Validate the token"): the
//! endpoint is `POST https://challenges.cloudflare.com/turnstile/v0/siteverify`;
//! the body can be `application/x-www-form-urlencoded` with `secret`,
//! `response` and the optional `remoteip`; the answer is JSON with
//! `success`, `hostname`, `action` and `error-codes`; a token has at most
//! 2 048 characters, is valid for 300 seconds and is meant for one use.

use serde::Deserialize;

/// The Siteverify endpoint.
pub const SITEVERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
/// The longest token, in characters (Cloudflare's limit).
pub const MAX_TOKEN_CHARS: usize = 2_048;
/// The largest answer that [`read_siteverify`] reads, in bytes.
pub const MAX_ANSWER_BYTES: usize = 16 * 1024;

/// What Turnstile decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turnstile {
    /// Cloudflare says that the token is valid, for the expected host name
    /// and action.
    Passed,
    /// The token is missing or not valid. Send nothing; show the form
    /// again so that the person can try once more.
    Refused(TurnstileRefusal),
    /// The answer is not clear: a network error, a status other than 200,
    /// an answer that cannot be read, an error of Cloudflare or of the
    /// secret. The app chooses: refuse (and say that nothing was sent), or
    /// let the other layers decide.
    Unclear,
}

/// Why Turnstile refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnstileRefusal {
    /// The body has no token: the widget did not run (for example without
    /// JavaScript).
    Missing,
    /// The token is longer than [`MAX_TOKEN_CHARS`] or has a control
    /// character.
    Malformed,
    /// Cloudflare refused the token (`invalid-input-response`,
    /// `missing-input-response`).
    Invalid,
    /// The token is older than 300 seconds or was used before
    /// (`timeout-or-duplicate`).
    Spent,
    /// The token was made on another host name.
    Hostname,
    /// The token was made for another action (another form).
    Action,
}

/// The Siteverify request. Deliberately without `Debug`: the body holds
/// the secret.
pub struct SiteverifyRequest {
    body: String,
}

impl SiteverifyRequest {
    /// The URL to `POST` to: [`SITEVERIFY_URL`].
    pub fn url(&self) -> &'static str {
        SITEVERIFY_URL
    }

    /// The `Content-Type` header.
    pub fn content_type(&self) -> &'static str {
        "application/x-www-form-urlencoded"
    }

    /// The body.
    pub fn body(&self) -> &str {
        &self.body
    }
}

/// The request that checks `token` (from [`crate::Accepted::turnstile_token`])
/// with the widget's `secret`. `remote_ip` is the client address
/// (`CF-Connecting-IP`), or `None`.
///
/// # Errors
///
/// No request is needed: [`Turnstile::Refused`] when the token is missing
/// or malformed, [`Turnstile::Unclear`] when the secret is empty.
pub fn siteverify(
    secret: &str,
    token: Option<&str>,
    remote_ip: Option<&str>,
) -> Result<SiteverifyRequest, Turnstile> {
    let token = match token {
        None | Some("") => return Err(Turnstile::Refused(TurnstileRefusal::Missing)),
        Some(token) => token,
    };
    if token.chars().count() > MAX_TOKEN_CHARS || token.chars().any(char::is_control) {
        return Err(Turnstile::Refused(TurnstileRefusal::Malformed));
    }
    if secret.is_empty() {
        return Err(Turnstile::Unclear);
    }
    let mut body = form_urlencoded::Serializer::new(String::new());
    body.append_pair("secret", secret);
    body.append_pair("response", token);
    if let Some(ip) = remote_ip.filter(|ip| !ip.is_empty()) {
        body.append_pair("remoteip", ip);
    }
    Ok(SiteverifyRequest {
        body: body.finish(),
    })
}

/// What the answer must say besides `success`.
#[derive(Clone, Copy, Debug)]
pub struct Expected<'a> {
    /// The host name of the site, for example `example.com`.
    pub hostname: &'a str,
    /// The action of the widget: the form name ([`crate::Form::html`] sets
    /// it as `data-action`).
    pub action: &'a str,
}

#[derive(Deserialize)]
struct Answer {
    success: bool,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    action: Option<String>,
    #[serde(default, rename = "error-codes")]
    error_codes: Vec<String>,
}

/// Reads the answer of Siteverify: its HTTP `status` and its `body` (at
/// most [`MAX_ANSWER_BYTES`]; a longer one is [`Turnstile::Unclear`]).
pub fn read_siteverify(status: u16, body: &[u8], expected: &Expected<'_>) -> Turnstile {
    if body.len() > MAX_ANSWER_BYTES {
        return Turnstile::Unclear;
    }
    let Ok(answer) = serde_json::from_slice::<Answer>(body) else {
        return Turnstile::Unclear;
    };
    if answer.success {
        if status != 200 {
            return Turnstile::Unclear;
        }
        if answer.hostname.as_deref() != Some(expected.hostname) {
            return Turnstile::Refused(TurnstileRefusal::Hostname);
        }
        if answer.action.as_deref() != Some(expected.action) {
            return Turnstile::Refused(TurnstileRefusal::Action);
        }
        return Turnstile::Passed;
    }
    let codes = &answer.error_codes;
    let of_token = |code: &String| {
        matches!(
            code.as_str(),
            "invalid-input-response" | "missing-input-response" | "timeout-or-duplicate"
        )
    };
    if codes.is_empty() || !codes.iter().all(of_token) {
        return Turnstile::Unclear;
    }
    if codes.iter().any(|code| code == "timeout-or-duplicate") {
        Turnstile::Refused(TurnstileRefusal::Spent)
    } else {
        Turnstile::Refused(TurnstileRefusal::Invalid)
    }
}
