//! The one error type of the crate.

use std::fmt;

/// The step that failed. It holds no value and no text of the database or of
/// the runtime, so it is safe in a log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An integer parameter is 2^53 or larger (or -2^53 or smaller). A
    /// JavaScript number would round it, so nothing ran.
    Integer,
    /// D1 refused the parameters, so nothing ran.
    Bind,
    /// The statement or the batch failed, or its answer was lost. A write may
    /// be stored: do not repeat one that must happen only one time.
    Run,
    /// A row does not have the columns that the caller reads.
    Row,
    /// More than one row, where at most one is possible.
    ManyRows,
    /// D1 gave no result for a statement, or no number of changed rows.
    Result,
    /// A row of the token table, or the name of the app, is not valid.
    Token,
    /// The configured origin is not an origin.
    Origin,
    /// The port of the configured origin is not written as a browser sends it:
    /// it is the default port of the scheme (`:443` with `https`, `:80` with
    /// `http`), 0, a number with a zero in front, or above 65535.
    OriginPort,
    /// The body of the request could not be read.
    Body,
    /// The runtime refused a header of the response.
    Header,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Integer => "D1: an integer parameter is too large",
            Self::Bind => "D1: the parameters were refused",
            Self::Run => "D1: the statement failed",
            Self::Row => "D1: a row has other columns",
            Self::ManyRows => "D1: more than one row",
            Self::Result => "D1: a result is missing",
            Self::Token => "token: the app or the stored row is not valid",
            Self::Origin => "the configured origin is not valid",
            Self::OriginPort => {
                "the configured origin has a port that a browser never sends: \
                 leave out :443 for https and :80 for http, and use no port 0"
            }
            Self::Body => "the request body could not be read",
            Self::Header => "a response header was refused",
        })
    }
}

impl std::error::Error for Error {}

impl From<Error> for worker::Error {
    fn from(error: Error) -> Self {
        Self::RustError(error.to_string())
    }
}
