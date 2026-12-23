-- newsletter: `newsletter::sql::SCHEMA`, the subscribers of the newsletter list.
-- Do not edit by hand. The Worker build fails when this file stops ending
-- with SCHEMA (src/newsletter_store.rs, `MIGRATION_MATCHES_CRATE`).

CREATE TABLE IF NOT EXISTS newsletter_subscribers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    list TEXT NOT NULL CHECK(typeof(list) = 'text' AND length(list) BETWEEN 1 AND 64),
    address TEXT NOT NULL
        CHECK(typeof(address) = 'text' AND length(address) BETWEEN 3 AND 254),
    mailbox TEXT NOT NULL
        CHECK(typeof(mailbox) = 'text' AND length(mailbox) BETWEEN 3 AND 254),
    name TEXT CHECK(name IS NULL OR (typeof(name) = 'text' AND length(name) BETWEEN 1 AND 100)),
    state TEXT NOT NULL CHECK(state IN ('pending', 'confirmed', 'unsubscribed')),
    consent TEXT
        CHECK(consent IS NULL OR (typeof(consent) = 'text' AND length(consent) BETWEEN 1 AND 64)),
    source TEXT NOT NULL CHECK(typeof(source) = 'text' AND length(source) BETWEEN 1 AND 64),
    token_digest BLOB UNIQUE CHECK(token_digest IS NULL
        OR (typeof(token_digest) = 'blob' AND length(token_digest) = 32)),
    token_at INTEGER CHECK(token_at IS NULL OR typeof(token_at) = 'integer'),
    sent_at_1 INTEGER NOT NULL CHECK(typeof(sent_at_1) = 'integer'),
    sent_at_2 INTEGER CHECK(sent_at_2 IS NULL OR typeof(sent_at_2) = 'integer'),
    sent_at_3 INTEGER CHECK(sent_at_3 IS NULL OR typeof(sent_at_3) = 'integer'),
    created_at INTEGER NOT NULL CHECK(typeof(created_at) = 'integer'),
    confirmed_at INTEGER CHECK(confirmed_at IS NULL OR typeof(confirmed_at) = 'integer'),
    unsubscribed_at INTEGER
        CHECK(unsubscribed_at IS NULL OR typeof(unsubscribed_at) = 'integer'),
    CHECK((state = 'unsubscribed') = (unsubscribed_at IS NOT NULL)),
    CHECK(state <> 'confirmed' OR (consent IS NOT NULL AND confirmed_at IS NOT NULL)),
    UNIQUE (list, mailbox)
);
CREATE INDEX IF NOT EXISTS newsletter_subscribers_state
    ON newsletter_subscribers(list, state);
CREATE INDEX IF NOT EXISTS newsletter_subscribers_mailbox
    ON newsletter_subscribers(mailbox);
CREATE INDEX IF NOT EXISTS newsletter_subscribers_pending
    ON newsletter_subscribers(token_at) WHERE state = 'pending';
