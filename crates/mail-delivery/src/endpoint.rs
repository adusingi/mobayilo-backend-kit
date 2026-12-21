//! Strict endpoint parsing. An endpoint is configuration, so it is checked
//! against a small allowlist instead of a general URL parser: `https` (or
//! `http` on a loopback host), a lowercase host, an optional port and a plain
//! path. User info, query, fragment, percent escapes and dot segments are
//! refused, so a credential can never sit in the URL and a host cannot be
//! disguised.

use crate::{InvalidInput, ZEPTOMAIL_ENDPOINT};

const MAX_ENDPOINT_BYTES: usize = 2048;
const MAILPIT_SEND_PATH: &str = "/api/v1/send";

/// A validated ZeptoMail send endpoint. The default is [`ZEPTOMAIL_ENDPOINT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZeptoMailEndpoint(String);

impl ZeptoMailEndpoint {
    /// Accepts `https://host[:port][/path]`, or `http://` only when the host is
    /// `127.0.0.1`, `[::1]` or `localhost` (a local test peer). The error is
    /// [`InvalidInput::Endpoint`] and never contains the value.
    pub fn parse(value: &str) -> Result<Self, InvalidInput> {
        let parsed = parse(value).ok_or(InvalidInput::Endpoint)?;
        if !parsed.https && !parsed.loopback {
            return Err(InvalidInput::Endpoint);
        }
        Ok(Self(value.to_owned()))
    }

    /// Returns the endpoint URL.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ZeptoMailEndpoint {
    fn default() -> Self {
        Self(ZEPTOMAIL_ENDPOINT.to_owned())
    }
}

/// Builds the Mailpit send URL `<base>/api/v1/send` from a base URL on a
/// loopback host (`127.0.0.1`, `[::1]` or `localhost`), `http` or `https`.
/// Any other host is refused with [`InvalidInput::MailpitUrl`], so a deployed
/// application never sends mail to a development sink by mistake.
pub(crate) fn mailpit_send_url(base: &str) -> Result<String, InvalidInput> {
    let base = base.strip_suffix('/').unwrap_or(base);
    let parsed = parse(base).ok_or(InvalidInput::MailpitUrl)?;
    if !parsed.loopback {
        return Err(InvalidInput::MailpitUrl);
    }
    let url = format!("{base}{MAILPIT_SEND_PATH}");
    if url.len() > MAX_ENDPOINT_BYTES {
        return Err(InvalidInput::MailpitUrl);
    }
    Ok(url)
}

struct Parsed {
    https: bool,
    loopback: bool,
}

fn parse(value: &str) -> Option<Parsed> {
    if value.len() > MAX_ENDPOINT_BYTES {
        return None;
    }
    let (https, rest) = if let Some(rest) = value.strip_prefix("https://") {
        (true, rest)
    } else {
        (false, value.strip_prefix("http://")?)
    };
    let (authority, path) = rest.find('/').map_or((rest, ""), |at| rest.split_at(at));
    if !valid_path(path) {
        return None;
    }
    let (host, port) = split_port(authority)?;
    if let Some(port) = port
        && !valid_port(port)
    {
        return None;
    }
    if host == "[::1]" {
        return Some(Parsed {
            https,
            loopback: true,
        });
    }
    if !valid_host(host) {
        return None;
    }
    Some(Parsed {
        https,
        loopback: matches!(host, "127.0.0.1" | "localhost"),
    })
}

fn split_port(authority: &str) -> Option<(&str, Option<&str>)> {
    if authority.starts_with('[') {
        let end = authority.find(']')?;
        let (host, tail) = authority.split_at(end + 1);
        return match tail {
            "" => Some((host, None)),
            _ => Some((host, Some(tail.strip_prefix(':')?))),
        };
    }
    Some(match authority.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    })
}

fn valid_port(port: &str) -> bool {
    (1..=5).contains(&port.len())
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|port| port != 0)
}

fn valid_host(host: &str) -> bool {
    (1..=253).contains(&host.len())
        && host.split('.').all(|label| {
            let bytes = label.as_bytes();
            (1..=63).contains(&bytes.len())
                && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
                && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
                && bytes
                    .iter()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        })
}

fn valid_path(path: &str) -> bool {
    path.is_empty()
        || (path.starts_with('/')
            && path.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~')
            })
            && path
                .split('/')
                .all(|segment| !matches!(segment, "." | "..")))
}
