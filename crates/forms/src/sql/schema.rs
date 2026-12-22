//! The schema of the storage contract.

/// The table and its indexes, for a D1 migration or a SQLite start-up.
///
/// `form_sends` has one row for each send that passed the daily limits,
/// written before the message goes out:
///
/// - `form`: the form name.
/// - `stamp_digest`: the keyed digest of the nonce of the stamp, unique,
///   so one stamp sends once.
/// - `client_digest`, `network_digest`: keyed digests of the client key
///   and the network key (see `rate-limit`), bound to the form. Never an
///   address.
/// - `sent_at`: Unix seconds.
/// - `replays`: how many times the stamp came again after its send. The
///   record statement reads it to tell a second send from a new one.
///
/// No column holds a name, an address or a message. Each count of the
/// record statement has its own index, so it needs no statistics (D1 runs
/// no `ANALYZE` by itself); `form_sends_time` serves the prune.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS form_sends (
    form TEXT NOT NULL CHECK(typeof(form) = 'text' AND length(form) BETWEEN 1 AND 64),
    stamp_digest BLOB NOT NULL UNIQUE
        CHECK(typeof(stamp_digest) = 'blob' AND length(stamp_digest) = 32),
    client_digest BLOB NOT NULL
        CHECK(typeof(client_digest) = 'blob' AND length(client_digest) = 32),
    network_digest BLOB NOT NULL
        CHECK(typeof(network_digest) = 'blob' AND length(network_digest) = 32),
    sent_at INTEGER NOT NULL CHECK(typeof(sent_at) = 'integer' AND sent_at >= 0),
    replays INTEGER NOT NULL DEFAULT 0 CHECK(typeof(replays) = 'integer' AND replays >= 0)
);
CREATE INDEX IF NOT EXISTS form_sends_client ON form_sends(client_digest, sent_at);
CREATE INDEX IF NOT EXISTS form_sends_network ON form_sends(network_digest, sent_at);
CREATE INDEX IF NOT EXISTS form_sends_form ON form_sends(form, sent_at);
CREATE INDEX IF NOT EXISTS form_sends_time ON form_sends(sent_at);
"#;
