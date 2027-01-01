//! A statement with parameters, and the statements of the logic crates.

use crate::Error;

/// The largest integer that a JavaScript number holds exactly: 2^53 - 1.
pub const MAX_INTEGER: i64 = (1 << 53) - 1;

/// One parameter. It deliberately has no `Debug`, because it can hold an
/// address or a digest.
#[derive(Clone, Copy)]
pub enum Param<'a> {
    /// SQL `NULL`.
    Null,
    /// An integer, from `-MAX_INTEGER` to [`MAX_INTEGER`]. Another one is
    /// [`Error::Integer`] before anything runs.
    Integer(i64),
    /// UTF-8 text.
    Text(&'a str),
    /// Bytes, stored as a BLOB.
    Blob(&'a [u8]),
}

/// A statement with its parameters. The `Statement` type of each logic crate
/// has it behind the feature of that crate; a product implements it for its
/// own statements.
pub trait Statement {
    /// The SQL text, with numbered parameters (`?1`, `?2`, ...). It is a
    /// constant: never put a value into it.
    fn sql(&self) -> &'static str;
    /// The parameters in the order of `?1`, `?2`, ...
    fn params(&self) -> Vec<Param<'_>>;
}

/// `n` as a JavaScript number, or [`Error::Integer`] when it would be rounded.
pub(super) fn number(n: i64) -> Result<f64, Error> {
    if n.unsigned_abs() > MAX_INTEGER.unsigned_abs() {
        return Err(Error::Integer);
    }
    Ok(n as f64)
}

/// [`Statement`] for the type `$statement` of a logic crate, with the match
/// arms from its `Value` to a [`Param`].
#[cfg(any(
    feature = "api-tokens",
    feature = "forms",
    feature = "newsletter",
    feature = "passwordless-auth",
    feature = "stripe-protocol"
))]
macro_rules! statement {
    ($statement:ty { $($value:pat => $param:expr),+ $(,)? }) => {
        impl Statement for $statement {
            fn sql(&self) -> &'static str {
                // The method of the crate, not the one of the trait.
                <$statement>::sql(self)
            }

            fn params(&self) -> Vec<Param<'_>> {
                let params = <$statement>::params(self).iter();
                params.map(|value| match value { $($value => $param),+ }).collect()
            }
        }
    };
}

#[cfg(feature = "api-tokens")]
mod tokens {
    use super::{Param, Statement};
    use api_tokens::sql::{self, Value};
    statement!(sql::Statement<'_> {
        Value::Integer(n) => Param::Integer(*n),
        Value::Text(text) => Param::Text(text),
        Value::Blob(bytes) => Param::Blob(bytes),
    });
}

#[cfg(feature = "forms")]
mod forms_sql {
    use super::{Param, Statement};
    use forms::sql::{self, Value};
    statement!(sql::Statement {
        Value::Integer(n) => Param::Integer(*n),
        Value::Text(text) => Param::Text(text),
        Value::Blob(bytes) => Param::Blob(bytes),
    });
}

#[cfg(feature = "newsletter")]
mod newsletter_sql {
    use super::{Param, Statement};
    use newsletter::sql::{self, Value};
    statement!(sql::Statement<'_> {
        Value::Null => Param::Null,
        Value::Integer(n) => Param::Integer(*n),
        Value::Text(text) => Param::Text(text),
        Value::Blob(bytes) => Param::Blob(&bytes[..]),
    });
}

#[cfg(feature = "passwordless-auth")]
mod auth {
    use super::{Param, Statement};
    use passwordless_auth::sql::{self, Value};
    statement!(sql::Statement<'_> {
        Value::Null => Param::Null,
        Value::Integer(n) => Param::Integer(*n),
        Value::Text(text) => Param::Text(text),
        Value::Blob(bytes) => Param::Blob(bytes),
    });
}

/// `topup-payments` and `subscription-payments` share this type.
#[cfg(feature = "stripe-protocol")]
mod payments {
    use super::{Param, Statement};
    use stripe_protocol::sql::{self, Value};
    statement!(sql::Statement {
        Value::Null => Param::Null,
        Value::Integer(n) => Param::Integer(*n),
        Value::Text(text) => Param::Text(text),
    });
}

#[cfg(all(
    test,
    feature = "api-tokens",
    feature = "forms",
    feature = "newsletter",
    feature = "passwordless-auth",
    feature = "stripe-protocol"
))]
#[path = "../tests/statement.rs"]
mod tests;
