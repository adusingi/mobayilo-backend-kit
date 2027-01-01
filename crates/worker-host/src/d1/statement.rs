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

/// So that one batch can hold statements of more than one type:
/// `&[&change as &dyn Statement, &record]`.
impl<S: Statement + ?Sized> Statement for &S {
    fn sql(&self) -> &'static str {
        (**self).sql()
    }

    fn params(&self) -> Vec<Param<'_>> {
        (**self).params()
    }
}

/// `n` as a JavaScript number, or [`Error::Integer`] when it would be rounded.
pub(super) fn number(n: i64) -> Result<f64, Error> {
    if n.unsigned_abs() > MAX_INTEGER.unsigned_abs() {
        return Err(Error::Integer);
    }
    Ok(n as f64)
}

/// [`Statement`] for the `sql::Statement` of a logic crate, with a [`Param`]
/// for each variant of its `sql::Value`.
#[cfg(any(
    feature = "agent-activity",
    feature = "api-tokens",
    feature = "forms",
    feature = "newsletter",
    feature = "passwordless-auth",
    feature = "stripe-protocol"
))]
macro_rules! statement {
    ($krate:ident $(<$life:lifetime>)? { $($kind:ident $(($v:ident))? => $param:expr),+ }) => {
        impl Statement for $krate::sql::Statement $(<$life>)? {
            fn sql(&self) -> &'static str {
                // The method of the crate, not the one of the trait.
                $krate::sql::Statement::sql(self)
            }

            fn params(&self) -> Vec<Param<'_>> {
                use $krate::sql::Value;
                let params = $krate::sql::Statement::params(self).iter();
                params
                    .map(|value| match value { $(Value::$kind $(($v))? => $param),+ })
                    .collect()
            }
        }
    };
}

#[cfg(feature = "agent-activity")]
statement!(agent_activity<'_> {
    Null => Param::Null,
    Integer(n) => Param::Integer(*n),
    Text(text) => Param::Text(text)
});

#[cfg(feature = "api-tokens")]
statement!(api_tokens<'_> {
    Integer(n) => Param::Integer(*n),
    Text(text) => Param::Text(text),
    Blob(bytes) => Param::Blob(bytes)
});

#[cfg(feature = "forms")]
statement!(forms {
    Integer(n) => Param::Integer(*n),
    Text(text) => Param::Text(text),
    Blob(bytes) => Param::Blob(bytes)
});

#[cfg(feature = "newsletter")]
statement!(newsletter<'_> {
    Null => Param::Null,
    Integer(n) => Param::Integer(*n),
    Text(text) => Param::Text(text),
    Blob(bytes) => Param::Blob(&bytes[..])
});

#[cfg(feature = "passwordless-auth")]
statement!(passwordless_auth<'_> {
    Null => Param::Null,
    Integer(n) => Param::Integer(*n),
    Text(text) => Param::Text(text),
    Blob(bytes) => Param::Blob(bytes)
});

// `topup-payments` and `subscription-payments` share this type.
#[cfg(feature = "stripe-protocol")]
statement!(stripe_protocol {
    Null => Param::Null,
    Integer(n) => Param::Integer(*n),
    Text(text) => Param::Text(text)
});

#[cfg(all(
    test,
    feature = "agent-activity",
    feature = "api-tokens",
    feature = "forms",
    feature = "newsletter",
    feature = "passwordless-auth",
    feature = "stripe-protocol"
))]
#[path = "../tests/statement.rs"]
mod tests;
