//! Settings from Worker variables and secrets. Every setting is checked
//! here, once per request, and a bad one stops the request (fail closed).

use forms::FormKeys;
use mail_delivery::{Deployment, MailTransport};
use newsletter::NewsletterKeys;
use passwordless_auth::ChallengeKeys;
use worker::Env;

/// The purpose of every challenge of this Worker.
pub const PURPOSE: &str = "sign-in";

/// The checked settings of one request.
pub struct Config {
    /// The app scope of every row (`APP_ID`), also the mail namespace:
    /// 1 to 64 bytes of `[a-z0-9.:_-]`.
    pub app: String,
    /// The brand in the email and the pages (`APP_NAME`).
    pub brand: String,
    /// The site's own origin (`APP_ORIGIN`), `https://` and no path, for
    /// example `https://example.com`. Never taken from the `Host` header.
    pub origin: String,
    /// Keys derived from the secret `AUTH_MASTER_KEY` (64 hex digits).
    pub keys: ChallengeKeys,
    /// The mail provider: ZeptoMail, Mailpit (development) or none.
    pub mail: MailTransport,
    /// The keys of the contact form, derived from the same master key with
    /// their own salt and labels.
    pub forms: FormKeys,
    /// The keys of the newsletter (confirmation digests and unsubscribe
    /// links), derived from the same master key with their own salt and
    /// labels. A new master key breaks the unsubscribe links in old emails
    /// (newsletter README, "Risks you accept", 1).
    pub newsletter: NewsletterKeys,
    /// Where the contact form sends its messages (`CONTACT_INBOX`), or
    /// `None`: the form then sends nothing and says so.
    pub contact_inbox: Option<String>,
}

/// Why the Worker cannot serve sign-in. It names the setting, never a value.
#[derive(Debug)]
pub struct ConfigError(pub &'static str);

/// Reads a secret or a variable; `.dev.vars` provides both in `wrangler dev`.
pub fn setting(env: &Env, name: &str) -> Option<String> {
    env.secret(name)
        .map(|value| value.to_string())
        .or_else(|_| env.var(name).map(|value| value.to_string()))
        .ok()
}

/// Only the exact value `development` selects development; anything else,
/// a missing value too, is production (mail-delivery README, "Selection rule").
fn deployment(setting: Option<&str>) -> Deployment {
    match setting {
        Some("development") => Deployment::Development,
        _ => Deployment::Production,
    }
}

impl Config {
    /// Loads and checks every setting.
    pub fn load(env: &Env) -> Result<Self, ConfigError> {
        let app = setting(env, "APP_ID").ok_or(ConfigError("APP_ID"))?;
        let valid_app = (1..=64).contains(&app.len())
            && app.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'.' | b':' | b'_' | b'-')
            });
        if !valid_app {
            return Err(ConfigError("APP_ID"));
        }
        let brand = setting(env, "APP_NAME").ok_or(ConfigError("APP_NAME"))?;
        let origin = setting(env, "APP_ORIGIN").ok_or(ConfigError("APP_ORIGIN"))?;
        if !valid_origin(&origin) {
            return Err(ConfigError("APP_ORIGIN"));
        }
        let master = setting(env, "AUTH_MASTER_KEY")
            .and_then(|hex| decode_hex::<32>(hex.trim()))
            .ok_or(ConfigError("AUTH_MASTER_KEY"))?;
        let keys = ChallengeKeys::new(&master).map_err(|_| ConfigError("AUTH_MASTER_KEY"))?;
        let forms = FormKeys::new(&master).map_err(|_| ConfigError("AUTH_MASTER_KEY"))?;
        let newsletter =
            NewsletterKeys::new(&master).map_err(|_| ConfigError("AUTH_MASTER_KEY"))?;
        let contact_inbox = match setting(env, "CONTACT_INBOX").filter(|v| !v.is_empty()) {
            Some(inbox) if crate::mail::valid_recipient(&inbox) => Some(inbox),
            Some(_) => return Err(ConfigError("CONTACT_INBOX")),
            None => None,
        };
        let deployment = deployment(setting(env, "APP_DEPLOYMENT").as_deref());
        let mail = MailTransport::from_vars(|name| setting(env, name), &app, deployment)
            .map_err(|_| ConfigError("mail settings"))?;
        Ok(Self {
            app,
            brand,
            origin,
            keys,
            mail,
            forms,
            newsletter,
            contact_inbox,
        })
    }
}

/// `https://host[:port]` in lowercase, without a path, query or user info.
fn valid_origin(origin: &str) -> bool {
    origin.strip_prefix("https://").is_some_and(|authority| {
        !authority.is_empty()
            && authority.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b':')
            })
    })
}

/// Lowercase or uppercase hexadecimal of exactly `N` bytes.
pub fn decode_hex<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != N * 2 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0_u8; N];
    for (byte, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let text = std::str::from_utf8(pair).ok()?;
        *byte = u8::from_str_radix(text, 16).ok()?;
    }
    Some(out)
}

/// Lowercase hexadecimal.
pub fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 32 random bytes from the platform (`crypto.getRandomValues`).
pub fn random_bytes() -> worker::Result<[u8; 32]> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| worker::Error::from("random source failed"))?;
    Ok(bytes)
}
