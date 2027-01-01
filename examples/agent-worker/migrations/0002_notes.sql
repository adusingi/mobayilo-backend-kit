-- The table of the tools, and one for the checks of src/checks.rs.
CREATE TABLE notes (
    id INTEGER PRIMARY KEY,
    principal TEXT NOT NULL,
    text TEXT NOT NULL,
    public INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE samples (
    id INTEGER PRIMARY KEY,
    number INTEGER,
    text TEXT,
    bytes BLOB
);
