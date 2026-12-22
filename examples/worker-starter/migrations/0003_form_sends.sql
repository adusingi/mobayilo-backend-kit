-- forms: `forms::sql::SCHEMA`, the one send per stamp and the daily limits
-- of the contact form. Do not edit by hand. The Worker build fails when this
-- file stops ending with SCHEMA (src/contact_store.rs, `MIGRATION_MATCHES_CRATE`).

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
