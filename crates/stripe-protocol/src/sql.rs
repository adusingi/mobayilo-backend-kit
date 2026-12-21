//! The statement type of the SQL contracts in `topup-payments` and
//! `subscription-payments`.
//!
//! The crates do no I/O. They return each statement as a constant SQL text
//! with numbered parameters (`?1`, `?2`, ...) and the values in that order.
//! A host runs them with its own driver: `D1Database::prepare(..).bind(..)`
//! and `batch` on a Cloudflare Worker, or one transaction on SQLite. The
//! texts are written for SQLite (the dialect of D1). D1 and SQLite are
//! supported; PostgreSQL is not supported in this release.
//!
//! **Integers on D1.** A Worker binds numbers as JavaScript doubles, which
//! are exact only up to [`MAX_SAFE_INTEGER`]. Every integer that the
//! contracts bind is far below it (times up to the year 9999, amounts and
//! units up to `i32::MAX`, flags). An adapter checks it anyway with
//! [`Statement::safe_for_d1`] and refuses a statement that is not.

/// The largest integer that a JavaScript number holds exactly: 2^53 - 1.
pub const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;

/// One SQL parameter value. Values are provider ids, amounts and times;
/// never a secret and never an email. A stored request body can hold the
/// host's free metadata, so `Debug` prints only the kind and the length of
/// a value, never the value itself (finding P-N1).
#[derive(Clone, PartialEq, Eq)]
pub enum Value {
    /// SQL `NULL`.
    Null,
    /// A 64-bit integer (Unix seconds, amounts in minor units, units, flags).
    Integer(i64),
    /// UTF-8 text (ids, states, currency).
    Text(String),
}

impl Value {
    /// `Text` for `Some`, `Null` for `None`.
    pub fn optional(value: Option<&str>) -> Self {
        value.map_or(Self::Null, |text| Self::Text(text.into()))
    }

    /// `Integer(1)` for true, `Integer(0)` for false.
    pub fn flag(value: bool) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Null => formatter.write_str("Null"),
            Self::Integer(_) => formatter.write_str("Integer(..)"),
            Self::Text(text) => write!(formatter, "Text({} bytes)", text.len()),
        }
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

/// A statement and its parameters, in the order of `?1`, `?2`, ...
/// `Debug` prints the SQL text and the kind of each parameter, never a
/// bound value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    sql: &'static str,
    params: Vec<Value>,
}

impl Statement {
    /// Pairs a constant SQL text with its parameters. Element `n` of `params`
    /// binds `?n+1`.
    pub fn new(sql: &'static str, params: Vec<Value>) -> Self {
        Self { sql, params }
    }

    /// The SQL text: one of the documented constants of the contract.
    pub fn sql(&self) -> &'static str {
        self.sql
    }

    /// The parameters; element `n` binds `?n+1`.
    pub fn params(&self) -> &[Value] {
        &self.params
    }

    /// True when every integer parameter is within ±[`MAX_SAFE_INTEGER`],
    /// so a D1 binding (a JavaScript number) holds it exactly.
    pub fn safe_for_d1(&self) -> bool {
        self.params.iter().all(|value| match value {
            Value::Integer(number) => number.unsigned_abs() <= MAX_SAFE_INTEGER.unsigned_abs(),
            Value::Null | Value::Text(_) => true,
        })
    }
}

/// The highest `?N` in `sql`, for tests that check that a statement binds
/// exactly the parameters it uses.
pub fn highest_parameter(sql: &str) -> usize {
    let bytes = sql.as_bytes();
    let mut highest = 0;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'?' {
            let start = index + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if let Ok(number) = sql[start..end].parse::<usize>() {
                highest = highest.max(number);
            }
            index = end;
        } else {
            index += 1;
        }
    }
    highest
}
