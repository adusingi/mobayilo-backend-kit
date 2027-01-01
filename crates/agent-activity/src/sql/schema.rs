//! The schema of the storage contract.

/// The table and its indexes, for a D1 migration or a SQLite start-up.
///
/// `agent_activity` has one row per record. The columns are the fields of
/// [`crate::Action`]; `at` is in Unix seconds and `target` can be `NULL`.
/// `id` only grows, also after a prune of every row, so a product can keep
/// "the last id that I have seen".
///
/// Each index ends with the row id, as every index of SQLite does:
///
/// - `agent_activity_principal` serves [`super::list`] and
///   [`super::prune_principal`].
/// - `agent_activity_token` serves [`super::list_for_token`].
/// - `agent_activity_time` serves [`super::prune`], and a daily summary for
///   all principals.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS agent_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    at INTEGER NOT NULL CHECK(at >= 0),
    token_id INTEGER NOT NULL,
    token_name TEXT NOT NULL,
    tool TEXT NOT NULL,
    interface TEXT NOT NULL,
    outcome TEXT NOT NULL,
    effect TEXT NOT NULL CHECK(effect IN ('read', 'change', 'publish')),
    target TEXT
);
CREATE INDEX IF NOT EXISTS agent_activity_principal
    ON agent_activity(app, principal);
CREATE INDEX IF NOT EXISTS agent_activity_token
    ON agent_activity(app, principal, token_id);
CREATE INDEX IF NOT EXISTS agent_activity_time
    ON agent_activity(app, at);
"#;
