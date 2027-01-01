//! The requests and responses of `agent-surface` in a Worker.

use crate::{Error, body};
use agent_surface::{Admission, MAX_BODY_BYTES};
use worker::{Headers, ResponseBuilder};

/// The public origin of the service, from the configuration of the product.
/// The links of the agent documents point there, and the origin rule of MCP
/// and A2A compares with it. Never make it from the URL or the `Host` header
/// of a request: in DNS rebinding that is the name of the attacker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin(String);

impl Origin {
    /// `https://<host>` or `https://<host>:<port>`, in lowercase, with nothing
    /// after it, not even a `/`. `http://` is accepted for `localhost` and
    /// `127.0.0.1` only. Leave out the default port, as a browser does: with it,
    /// the pages of the own site would be refused. Anything else is
    /// [`Error::Origin`] or [`Error::OriginPort`]; answer 503 then.
    pub fn new(configured: &str) -> Result<Self, Error> {
        let (scheme, authority) = configured.split_once("://").ok_or(Error::Origin)?;
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        };
        let host_ok = !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
        let default_port = match scheme {
            "https" => 443,
            "http" if matches!(host, "localhost" | "127.0.0.1") => 80,
            _ => return Err(Error::Origin),
        };
        let digits = port.is_none_or(|port| port.bytes().all(|b| b.is_ascii_digit()));
        if !host_ok || !digits {
            return Err(Error::Origin);
        }
        // A browser writes no zero in front, so `:08443` is never equal.
        let port_ok = port.is_none_or(|port| {
            !port.starts_with('0') && port.parse::<u16>().is_ok_and(|port| port != default_port)
        });
        if port_ok {
            Ok(Self(configured.to_owned()))
        } else {
            Err(Error::OriginPort)
        }
    }

    /// The text, as it was configured.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `req` as a request of `agent-surface`, with the real method and the
/// configured `origin`.
///
/// The body is read only when `admission`, the decision of `caller::caller`,
/// lets the request go on. A caller that is refused costs no body: the body
/// stays empty, and `Registry::handle` gives the refusal without it, and
/// without the id of the message, which nobody read.
///
/// At most `MAX_BODY_BYTES` and one byte of the body come into memory, and
/// `Content-Length` is not read, because it can be missing or wrong. A larger
/// body is cut there: `Registry::handle` then answers 413 in the form of the
/// interface and runs nothing. Do not use the body of this request for a
/// route of your own.
pub async fn request(
    req: &mut worker::Request,
    origin: &Origin,
    admission: &Admission,
) -> Result<agent_surface::Request, Error> {
    let goes_on = matches!(admission, Admission::Anonymous | Admission::Allowed);
    let body = match req.inner().body() {
        Some(_) if goes_on => {
            let chunks = req.stream().map_err(|_| Error::Body)?;
            body::read(chunks, MAX_BODY_BYTES)
                .await
                .map_err(|_| Error::Body)?
        }
        _ => Vec::new(),
    };
    Ok(agent_surface::Request {
        method: crate::method(req),
        origin: origin.0.clone(),
        path: req.path(),
        query: query(&req.inner().url()).to_owned(),
        headers: req.headers().entries().collect(),
        body,
    })
}

/// The raw query string of `url`, without `?`.
fn query(url: &str) -> &str {
    let url = url.split_once('#').map_or(url, |(url, _)| url);
    url.split_once('?').map_or("", |(_, query)| query)
}

/// `answer` as a response of the Worker. A header that comes two times stays
/// two headers.
pub fn response(answer: agent_surface::Response) -> Result<worker::Response, Error> {
    let headers = Headers::new();
    for (name, value) in &answer.headers {
        headers.append(name, value).map_err(|_| Error::Header)?;
    }
    let builder = ResponseBuilder::new()
        .with_status(answer.status)
        .with_headers(headers);
    // The Fetch standard allows no body, also no empty one, for a status like
    // 204. The local runtime accepts an empty one.
    Ok(if answer.body.is_empty() {
        builder.empty()
    } else {
        builder.fixed(answer.body)
    })
}

#[cfg(test)]
#[path = "tests/surface.rs"]
mod tests;
