//! One HTTP call: a time limit, a size limit and no redirect.

use std::io::Read;
use std::time::Instant;

use reqwest::blocking::{Client as Http, ClientBuilder, Response};
use reqwest::header::{ACCEPT, CONTENT_TYPE, LOCATION, RETRY_AFTER, WWW_AUTHENTICATE};
use reqwest::{Method, NoProxy, Proxy, Url, redirect};
use serde_json::value::RawValue;

use crate::answer::{Answer, missing_permission};
use crate::app::App;
use crate::error::{CliError, Exit};
use crate::machine::{Limits, Machine};
use crate::output::Output;
use crate::token::Token;

/// The header that tells the server which interface called.
pub(crate) const SURFACE: (&str, &str) = ("X-Agent-Surface", "cli");

/// One call to the API of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCall {
    /// The method, in capitals.
    pub method: &'static str,
    /// The path and the encoded query, for example `/api/v1/items?limit=5`.
    pub target: String,
    /// The JSON body.
    pub body: Option<String>,
    /// The same call can run two times with no harm: it only reads, or the
    /// second one changes nothing more. Only then does a hint say "try again"
    /// after an answer that was lost.
    pub repeatable: bool,
}

impl ApiCall {
    /// A `GET` of `target`.
    pub fn get(target: impl Into<String>) -> Self {
        Self {
            method: "GET",
            target: target.into(),
            body: None,
            repeatable: true,
        }
    }
}

/// The client for one server.
pub(crate) struct Client {
    http: Http,
    server: String,
    limits: Limits,
    /// The command that lists all commands.
    commands: String,
}

impl Client {
    pub(crate) fn new(app: &App, server: &str, machine: &Machine) -> Result<Self, CliError> {
        let limits = machine.limits;
        let builder = Http::builder()
            .user_agent(format!("{}/{}", app.name, app.version))
            .redirect(redirect::Policy::none())
            .connect_timeout(limits.connect)
            .timeout(limits.total)
            .no_proxy();
        let http = proxy(builder, machine)?
            .build()
            .map_err(|e| CliError::local("client_error", reason(&e)))?;
        Ok(Self {
            http,
            server: server.to_owned(),
            limits,
            commands: format!("{} commands", app.name),
        })
    }

    /// The full address of `target`, which must stay on the server.
    pub(crate) fn url(&self, target: &str) -> Result<Url, CliError> {
        Url::parse(&format!("{}{target}", self.server))
            .ok()
            .filter(|url| url.origin().ascii_serialization() == self.server)
            .ok_or_else(|| {
                CliError::local(
                    "internal_error",
                    "The path of the call is not on the server",
                )
            })
    }

    /// Sends `call` and gives the `data` of the envelope as it came.
    pub(crate) fn call(
        &self,
        call: &ApiCall,
        token: Option<&Token>,
        output: &Output,
    ) -> Result<Box<RawValue>, CliError> {
        let url = self.url(&call.target)?;
        let host = url.host_str().unwrap_or_default().to_owned();
        let working = output.working(&format!("Calling {host}..."));
        let started = Instant::now();
        let result = self
            .send(call, url, token)
            .and_then(|response| self.read(call, response, started));
        drop(working);
        let time = started.elapsed().as_millis();
        let auth = token.map_or_else(|| "no token".to_owned(), |t| format!("token {t}"));
        let (status, rest) = match &result {
            Ok(answer) => (
                answer.status.to_string(),
                format!("{} bytes", answer.body.len()),
            ),
            Err(e) => ("no answer".to_owned(), e.message.clone()),
        };
        output.debug(&format!(
            "{} {}{} ({auth}): {status}, {rest}, {time} ms",
            call.method, self.server, call.target
        ));
        let answer = result?;
        if let Some(location) = &answer.location {
            output.debug(&format!("redirect to {location}, not followed"));
        }
        answer.data(&self.server).map_err(|e| {
            if answer.can_be_done() && !call.repeatable {
                self.unsure(e)
            } else {
                e
            }
        })
    }

    fn send(&self, call: &ApiCall, url: Url, token: Option<&Token>) -> Result<Response, CliError> {
        let method = Method::from_bytes(call.method.as_bytes()).map_err(|_| {
            CliError::local("internal_error", "The method of the call is not valid")
        })?;
        let mut request = self
            .http
            .request(method, url)
            .header(SURFACE.0, SURFACE.1)
            .header(ACCEPT, "application/json");
        if let Some(token) = token {
            request = request.bearer_auth(token.secret());
        }
        if let Some(body) = &call.body {
            request = request
                .header(CONTENT_TYPE, "application/json")
                .body(body.clone());
        }
        request.send().map_err(|e| {
            // With no connection, the server got nothing.
            if e.is_connect() {
                self.unreachable(&reason(&e))
            } else {
                self.lost(call, &reason(&e))
            }
        })
    }

    /// Reads the answer. The client gives each read its own time, so a server
    /// that sends one byte at a time needs the check of the whole time here.
    fn read(
        &self,
        call: &ApiCall,
        mut response: Response,
        started: Instant,
    ) -> Result<Answer, CliError> {
        let header = |name| {
            let value = response.headers().get(name)?;
            Some(value.to_str().ok()?.to_owned())
        };
        let mut answer = Answer {
            status: response.status().as_u16(),
            retry_after: header(RETRY_AFTER).and_then(|v| v.parse().ok()),
            location: header(LOCATION),
            permission: header(WWW_AUTHENTICATE).and_then(|v| missing_permission(&v)),
            body: Vec::new(),
        };
        let mut part = [0; 16 * 1024];
        loop {
            let size = response
                .read(&mut part)
                .map_err(|e| self.lost(call, &format!("the answer stopped: {e}")))?;
            if size == 0 {
                return Ok(answer);
            }
            answer.body.extend_from_slice(&part[..size]);
            if answer.body.len() > self.limits.bytes {
                let limit = self.limits.bytes;
                let mut error = CliError::network(format!(
                    "The answer of {} is larger than {limit} bytes",
                    self.server
                ));
                error.code = "answer_too_large".to_owned();
                error.status = Some(answer.status);
                let error = error.hint("Ask for less, for example with a limit or a filter");
                return Err(if answer.can_be_done() && !call.repeatable {
                    self.unsure(error)
                } else {
                    error
                });
            }
            if started.elapsed() > self.limits.total {
                return Err(self.lost(call, "the answer took too long"));
            }
        }
    }

    fn unreachable(&self, reason: &str) -> CliError {
        CliError::network(format!("Cannot reach {}: {reason}", self.server))
            .hint("Check the connection and the address of the server, then try again")
    }

    /// The request went out and no whole answer came back. A change can be
    /// done, so it has an error of its own: `answer_lost`.
    fn lost(&self, call: &ApiCall, reason: &str) -> CliError {
        if call.repeatable {
            return self.unreachable(reason);
        }
        let message = format!("The answer of {} was lost: {reason}", self.server);
        self.unsure(CliError::new(Exit::Network, "answer_lost", message))
    }

    /// `error` with a hint that does not say "try again".
    fn unsure(&self, error: CliError) -> CliError {
        error.hint(format!(
            "The change may have happened. Look if it is there before you run this command \
             again. All commands: {}",
            self.commands
        ))
    }
}

/// The proxy of the variables `HTTPS_PROXY` and `NO_PROXY`. It is only for
/// `https`, where the proxy sees no content; `HTTP_PROXY` is never read.
fn proxy(builder: ClientBuilder, machine: &Machine) -> Result<ClientBuilder, CliError> {
    let variable = |upper: &str| {
        machine
            .variable(&upper.to_lowercase())
            .or_else(|| machine.variable(upper))
    };
    let address = variable("HTTPS_PROXY").or_else(|| variable("ALL_PROXY"));
    let Some(address) = address else {
        return Ok(builder);
    };
    let proxy = Proxy::https(address)
        .map_err(|_| CliError::usage("HTTPS_PROXY is not the address of a proxy"))?;
    let except = variable("NO_PROXY").and_then(|list| NoProxy::from_string(&list));
    Ok(builder.proxy(proxy.no_proxy(except)))
}

/// The cause of a failed request in plain words, without the address.
fn reason(error: &reqwest::Error) -> String {
    let what = if error.is_timeout() {
        return "no answer in time".to_owned();
    } else if error.is_connect() {
        "no connection"
    } else {
        "the request failed"
    };
    let mut cause = std::error::Error::source(error);
    let mut last = None;
    while let Some(error) = cause {
        last = Some(error.to_string());
        cause = error.source();
    }
    last.map_or_else(|| what.to_owned(), |cause| format!("{what} ({cause})"))
}
