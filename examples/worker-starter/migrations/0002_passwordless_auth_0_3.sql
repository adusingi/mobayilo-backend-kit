-- passwordless-auth 0.3.0: `passwordless_auth::sql::MIGRATION_0_3`, after 0001
-- (the schema of 0.2.0). Do not edit by hand. The Worker build fails when this
-- file stops ending with MIGRATION_0_3 (src/store.rs, `MIGRATION_MATCHES_CRATE`).

ALTER TABLE passwordless_sends ADD COLUMN network_digest BLOB
    CHECK(network_digest IS NULL OR length(network_digest) = 32);
CREATE INDEX IF NOT EXISTS passwordless_sends_network
    ON passwordless_sends(app, network_digest, sent_at);
