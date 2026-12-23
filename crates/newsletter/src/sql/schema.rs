//! The schema of the storage contract.

/// The table and its indexes, for a D1 migration or a SQLite start-up.
///
/// `newsletter_subscribers` has one row for each inbox of each list:
///
/// - `id`: `AUTOINCREMENT`, so an id is never used again after a delete,
///   and an old unsubscribe link never belongs to another person.
/// - `list`, `mailbox`: the list name and the inbox
///   ([`crate::Subscription::mailbox`]), unique together, so every alias of
///   one inbox is one row with one set of send limits.
/// - `address`: the address in lowercase as typed, the one that the newest
///   confirmation email went to. It is readable: the app must send to it.
/// - `name`: optional; a suggestion of the subscribe until the confirm
///   writes the name that the person chose.
/// - `state`: `pending` (never confirmed), `confirmed` or `unsubscribed`.
///   A row never goes back to `pending`: an unsubscribed row that gets a
///   new confirmation email stays `unsubscribed` until its confirm.
/// - `consent`: the version of the consent text of the confirm page that
///   the person confirmed; `NULL` before the first confirm. `source`: the
///   form of the newest subscribe, a constant of the app.
/// - `token_digest`, `token_at`: the keyed digest of the newest
///   confirmation token and its time. Never the token. Cleared at
///   unsubscribe, so an old confirmation link never subscribes again.
/// - `sent_at_1` to `sent_at_3`: the times of the three newest
///   confirmation emails, newest first, for the send limits.
/// - `created_at`, `confirmed_at`, `unsubscribed_at`: the times of the
///   steps, in Unix seconds. `unsubscribed_at` is set exactly while the
///   state is `unsubscribed` (a confirm clears it), and a confirmed row has
///   a consent version and a `confirmed_at`.
///
/// Each statement uses an index without statistics (D1 runs no `ANALYZE`
/// by itself): the two unique indexes, `newsletter_subscribers_state` for
/// the pages and the counts, `newsletter_subscribers_mailbox` for a
/// forget, and the partial `newsletter_subscribers_pending` for the prune.
pub const SCHEMA: &str = r#"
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
"#;
