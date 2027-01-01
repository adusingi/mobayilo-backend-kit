//! A fake of the host's D1 adapter (the same as in the tests of
//! rate-limit) for the `api_tokens` table: it stores
//! the rows that `api_tokens::sql::create` builds, and runs
//! `FIND_ACTIVE_TOKEN` with the meaning of its SQL.

use api_tokens::sql::{self, CreateMode, FoundRow, Statement, Value};
use api_tokens::{NewToken, Permissions};
use std::cell::{Cell, RefCell};

/// The error of the host's store. The README code needs
/// `From<api_tokens::Error>`.
#[derive(Debug)]
pub enum StoreError {
    /// The crate refused an input or a stored row (here: never).
    Refused,
    /// The database did not answer.
    Database,
}

impl From<api_tokens::Error> for StoreError {
    fn from(_: api_tokens::Error) -> Self {
        Self::Refused
    }
}

/// One row of `api_tokens`, with the columns that the lookup reads.
struct Row {
    id: i64,
    app: String,
    principal: String,
    name: String,
    digest: Vec<u8>,
    revoked: bool,
    permissions: String,
}

/// The rows, the number of lookups, and whether the database fails.
#[derive(Default)]
pub struct Store {
    rows: RefCell<Vec<Row>>,
    lookups: Cell<usize>,
    pub failing: bool,
}

impl Store {
    /// Stores `token` for `principal` in `app`, which may do `may`, with the
    /// statement of `sql::create`; `revoked` marks it revoked at once.
    /// Returns its id.
    pub fn insert(
        &self,
        app: &str,
        principal: &str,
        token: &NewToken,
        may: &Permissions,
        revoked: bool,
    ) -> i64 {
        let batch =
            sql::create(app, principal, token, "CI", may, CreateMode::AtMost(10), 1).unwrap();
        let [insert] = batch.statements() else {
            panic!("AtMost is one statement");
        };
        assert_eq!(insert.sql(), sql::CREATE_TOKEN);
        let [
            Value::Text(app),
            Value::Text(principal),
            Value::Blob(digest),
            Value::Text(_hint),
            Value::Text(name),
            Value::Integer(_now),
            Value::Text(permissions),
            ..,
        ] = insert.params()
        else {
            panic!("?1 app, ?2 principal, ?3 digest, ?7 permissions");
        };
        let mut rows = self.rows.borrow_mut();
        let id = i64::try_from(rows.len()).unwrap_or(i64::MAX) + 1;
        rows.push(Row {
            id,
            app: (*app).to_owned(),
            principal: (*principal).to_owned(),
            name: (*name).to_owned(),
            digest: digest.to_vec(),
            revoked,
            permissions: (*permissions).to_owned(),
        });
        id
    }

    /// The number of statements that ran on the store.
    pub fn lookups(&self) -> usize {
        self.lookups.get()
    }

    /// Runs `FIND_ACTIVE_TOKEN` (`?1` app, `?2` digest, active only) and
    /// gives its first row, as `first` of D1 does.
    pub async fn first_row(
        &self,
        statement: &Statement<'_>,
    ) -> Result<Option<FoundRow>, StoreError> {
        self.lookups.set(self.lookups.get() + 1);
        if self.failing {
            return Err(StoreError::Database);
        }
        assert_eq!(statement.sql(), sql::FIND_ACTIVE_TOKEN);
        let [Value::Text(app), Value::Blob(digest)] = statement.params() else {
            panic!("?1 app, ?2 digest");
        };
        let rows = self.rows.borrow();
        let found = rows
            .iter()
            .find(|row| row.app == *app && row.digest == *digest && !row.revoked);
        Ok(found.map(|row| FoundRow {
            id: row.id,
            principal: row.principal.clone(),
            name: row.name.clone(),
            digest: row.digest.clone(),
            last_used_at: None,
            permissions: row.permissions.clone(),
        }))
    }
}
