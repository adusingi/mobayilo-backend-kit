//! The errors of a program and the one list of exit codes.

use serde::Serialize;

use crate::plain;
use crate::token::safe;

/// The exit code of a program. The list is the same for every program and a
/// part of its interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Exit {
    /// The command did its work.
    Success = 0,
    /// Something on this computer failed: a file, the keychain, the output.
    Local = 1,
    /// The command line is wrong.
    Usage = 2,
    /// There is no token, or the server refused it.
    Token = 3,
    /// The thing does not exist.
    NotFound = 4,
    /// The server refused the input.
    Refused = 5,
    /// Too many requests.
    RateLimit = 6,
    /// The server cannot be reached, or it failed.
    Network = 7,
}

impl Exit {
    /// Every exit code, in order.
    pub const ALL: [Self; 8] = [
        Self::Success,
        Self::Local,
        Self::Usage,
        Self::Token,
        Self::NotFound,
        Self::Refused,
        Self::RateLimit,
        Self::Network,
    ];

    /// The number.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// What the number means, for the help.
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Local => "a problem on this computer: a file, the keychain, the output",
            Self::Usage => "the command line is wrong",
            Self::Token => "no token, or the server refused the token",
            Self::NotFound => "not found",
            Self::Refused => "the server refused the input",
            Self::RateLimit => "too many requests: wait, then try again",
            Self::Network => "the server cannot be reached, or it failed",
        }
    }

    /// The exit code for the HTTP status of a refusal.
    const fn of_status(status: u16) -> Self {
        match status {
            401 | 403 => Self::Token,
            404 | 405 | 410 => Self::NotFound,
            429 => Self::RateLimit,
            408 => Self::Network,
            400..=499 => Self::Refused,
            _ => Self::Network,
        }
    }
}

/// A failed command: what happened, and how to correct it.
///
/// For people it is two lines, the hint last. With `--json` it is
/// `{"error":{"code","message","hint","status"}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct CliError {
    /// A fixed code: the code of the server (`not_found`, `conflict`) or a
    /// code of this crate (`usage_error`, `no_token`, `network_error`).
    pub code: String,
    /// What happened, in plain words.
    pub message: String,
    /// How to correct it, with the exact next command when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// The HTTP status, when the server answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// The exit code of the program.
    #[serde(skip)]
    pub exit: Exit,
    /// The token is good, and it does not have this permission. Empty: the
    /// server gave no name.
    #[serde(skip)]
    pub(crate) permission: Option<String>,
}

impl CliError {
    /// An error with this exit code, code and message.
    pub fn new(exit: Exit, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            hint: None,
            status: None,
            exit,
            permission: None,
        }
    }

    /// `usage_error`, exit 2: the command line is wrong.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(Exit::Usage, "usage_error", message)
    }

    /// Exit 1: something on this computer failed.
    pub fn local(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Exit::Local, code, message)
    }

    /// `network_error`, exit 7: the server cannot be reached.
    pub fn network(message: impl Into<String>) -> Self {
        Self::new(Exit::Network, "network_error", message)
    }

    /// The refusal of a server. The exit code follows the HTTP status.
    pub(crate) fn from_status(
        status: u16,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        let mut error = Self::new(Exit::of_status(status), code, message);
        error.status = Some(status);
        error
    }

    /// Says how to correct it.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// As [`hint`](Self::hint), but an existing hint stays.
    #[must_use]
    pub(crate) fn or_hint(mut self, hint: impl FnOnce() -> String) -> Self {
        self.hint.get_or_insert_with(hint);
        self
    }

    /// The error with plain and short texts that hold no token. The hint is not
    /// cut: it can be a command.
    #[must_use]
    pub(crate) fn safe(mut self, prefix: &str) -> Self {
        self.code = plain::cut(safe(&self.code, prefix));
        self.message = plain::cut(safe(&self.message, prefix));
        self.hint = self.hint.map(|hint| safe(&hint, prefix));
        // A hint is made from it later, and `doctor` prints a hint as data.
        self.permission = self.permission.map(|name| safe(&name, prefix));
        self
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for CliError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_gives_its_exit_code() {
        for (status, exit) in [
            (400, 5),
            (401, 3),
            (403, 3),
            (404, 4),
            (409, 5),
            (413, 5),
            (422, 5),
            (429, 6),
            (500, 7),
            (502, 7),
            (503, 7),
        ] {
            let error = CliError::from_status(status, "x", "x");
            assert_eq!(error.exit.code(), exit, "{status}");
            assert_eq!(error.status, Some(status));
        }
    }

    #[test]
    fn the_list_is_complete_and_in_order() {
        for (i, exit) in Exit::ALL.iter().enumerate() {
            assert_eq!(usize::from(exit.code()), i);
        }
    }
}
