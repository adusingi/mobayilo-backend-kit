//! The answer of a server: the `success` envelope, and what a refusal means.

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::error::CliError;
use crate::plain;

/// The success envelope. `data` is not an `Option`: `null` is data too.
#[derive(Deserialize)]
struct Success {
    success: bool,
    data: Box<RawValue>,
}

/// The error envelope.
#[derive(Deserialize)]
struct Failure {
    error: Refusal,
}

#[derive(Deserialize)]
struct Refusal {
    code: String,
    message: String,
}

/// An answer, before the envelope is read.
pub(crate) struct Answer {
    pub status: u16,
    pub retry_after: Option<u64>,
    pub location: Option<String>,
    /// See [`missing_permission`].
    pub permission: Option<String>,
    pub body: Vec<u8>,
}

impl Answer {
    /// The server can have made the change, also when the answer is no good:
    /// it said yes (a 303 too: "see the result there"), or it failed on the way.
    pub(crate) const fn can_be_done(&self) -> bool {
        matches!(self.status, 200..=299 | 303 | 408 | 500..)
    }

    /// The data of the envelope, or the error of `server`.
    pub(crate) fn data(&self, server: &str) -> Result<Box<RawValue>, CliError> {
        let good = (200..300).contains(&self.status);
        if good
            && let Ok(envelope) = serde_json::from_slice::<Success>(&self.body)
            && envelope.success
        {
            return Ok(envelope.data);
        }
        if !good && let Ok(Failure { error }) = serde_json::from_slice(&self.body) {
            let mut refusal = CliError::from_status(self.status, error.code, error.message);
            if self.status == 403 {
                refusal.permission.clone_from(&self.permission);
            }
            return Err(match (self.status, self.retry_after) {
                (429, Some(1)) => refusal.hint("Wait 1 second, then try again"),
                (429, Some(seconds)) => {
                    refusal.hint(format!("Wait {seconds} seconds, then try again"))
                }
                (429, None) => refusal.hint("Wait a minute, then try again"),
                (408 | 500.., _) => refusal.hint("The server failed. Try again later"),
                _ => refusal,
            });
        }
        // A page of a proxy or of another site: a problem of the server for
        // every status, so the exit code is 7 and not 4 or 5.
        let what = if (300..400).contains(&self.status) {
            "a redirect, which is not followed"
        } else {
            "not an answer of this API"
        };
        let mut error = CliError::network(format!("{server} sent status {}: {what}", self.status));
        error.code = "unexpected_answer".to_owned();
        error.status = Some(self.status);
        Err(error.hint("Check the address of the server"))
    }
}

/// The permission that a `WWW-Authenticate` header names as missing
/// (`insufficient_scope`, RFC 6750): empty when it gives no name. `None`: the
/// header is about something else.
pub(crate) fn missing_permission(header: &str) -> Option<String> {
    if parameter(header, "error")? != "insufficient_scope" {
        return None;
    }
    Some(plain::short(parameter(header, "scope").unwrap_or_default()))
}

/// The value of the parameter `name`, with or without quotes.
fn parameter<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = header;
    while let Some((before, after)) = rest.split_once('=') {
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => after.split_once([',', ' ']).unwrap_or((after, "")),
        };
        let found = before.rsplit([' ', ',']).next()?;
        if found.eq_ignore_ascii_case(name) {
            return Some(value);
        }
        rest = next;
    }
    None
}
