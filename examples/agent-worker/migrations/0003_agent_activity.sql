-- `agent_activity::sql::SCHEMA`; a test compares them.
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
