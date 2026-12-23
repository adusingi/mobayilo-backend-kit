//! A newsletter list: people subscribe, confirm by email (double opt-in),
//! and unsubscribe with a link that works for a person and for the
//! one-click `POST` of a mail client (RFC 8058).
//!
//! The crate is pure: no I/O, no database and no clock. The app passes the
//! time, runs the SQL of [`sql`] with its own driver (D1 on a Worker, SQLx
//! on SQLite), reads the form with `forms`, limits requests with
//! `rate-limit`, and sends the confirmation email with `mail-delivery`. The
//! crate does **not** send the newsletter.
//!
//! The steps:
//!
//! 1. [`Subscription::new`] checks the address (its inbox,
//!    [`Subscription::mailbox`], is the key of the row), a name and the
//!    source; [`sql::subscribe`] makes a new confirmation token and ONE
//!    guarded statement; [`sql::Subscribe::decide`] gives the token only
//!    when the statement stored it. Show [`SUBSCRIBE_ANSWER`] in every case
//!    but a storage failure, and send the email after the answer.
//! 2. [`confirmation_email`] writes the email with the link to the confirm
//!    page. The page (`GET`) reads [`sql::confirm_page`] and changes
//!    nothing; it shows the name in a field and the consent sentence. Its
//!    button (`POST`) runs [`sql::confirm`], a batch of two statements,
//!    with the name and the consent version of that `POST` ([`Consent`]).
//! 3. [`NewsletterKeys::unsubscribe_url`] and [`unsubscribe_headers`] give
//!    the link of each newsletter email. [`UnsubscribeLink::read`] checks
//!    it; only a `POST` gets the batch of [`sql::unsubscribe`].
//! 4. [`sql`] also reads the confirmed subscribers in pages, counts them by
//!    state, forgets one inbox, and prunes old pending rows.
//!
//! Keys, tokens, requests and statements have no `Debug` that shows them:
//!
//! ```compile_fail,E0277
//! let keys = newsletter::NewsletterKeys::new(&[7; 32]).unwrap();
//! println!("{:?}", keys);
//! ```
//!
//! ```compile_fail,E0277
//! let s = newsletter::Subscription::new("news", "ana@example.com", None, "footer").unwrap();
//! println!("{:?}", s);
//! ```
//!
//! ```compile_fail,E0277
//! let statement = newsletter::sql::prune(1_766_000_000).unwrap();
//! println!("{:?}", statement.params()[0]);
//! ```
//!
//! ```compile_fail,E0277
//! let keys = newsletter::NewsletterKeys::new(&[7; 32]).unwrap();
//! let s = newsletter::Subscription::new("news", "ana@example.com", None, "footer").unwrap();
//! let decision = newsletter::sql::subscribe(&keys, &s, 1_766_000_000).unwrap().decide(Ok(1));
//! println!("{:?}", decision);
//! ```
//!
//! ```compile_fail,E0277
//! let keys = newsletter::NewsletterKeys::new(&[7; 32]).unwrap();
//! let url = keys.unsubscribe_url("news", 1, "https://example.com/u").unwrap();
//! let link = newsletter::UnsubscribeLink::read(&keys, "news", &url[22..]).unwrap();
//! println!("{:?}", link);
//! ```
//!
//! ```compile_fail,E0277
//! let headers = newsletter::unsubscribe_headers("https://example.com/u?t=1.00").unwrap();
//! println!("{:?}", headers);
//! ```
//!
//! ```compile_fail,E0277
//! let link = newsletter::ConfirmLink::read("t=00").unwrap();
//! println!("{:?}", link);
//! ```
//!
//! Modules: `keys` derives the keys and makes the tokens, `subscription`
//! checks the input of a subscribe, `link` reads and writes the links and
//! the headers, `email` writes the confirmation email, [`sql`] holds the
//! storage contract.

mod email;
mod keys;
mod link;
pub mod sql;
mod subscription;

pub use email::{Branding, Confirmation, ENGLISH, Email, Texts, confirmation_email};
pub use keys::{ConfirmToken, MASTER_KEY_BYTES, NewsletterKeys};
pub use link::{
    ConfirmLink, LIST_UNSUBSCRIBE_POST, MAX_HEADER_URL_BYTES, MAX_PAGE_URL_BYTES, TOKEN_FIELD,
    UnsubscribeHeaders, UnsubscribeLink, unsubscribe_headers,
};
pub use subscription::{Consent, MAX_ADDRESS_BYTES, MAX_LABEL_BYTES, MAX_NAME_CHARS, Subscription};

/// The text that the visitor sees after every subscribe whose storage
/// worked: a new address, a pending one, an unsubscribed one, a confirmed
/// one, and a refused repeat. A different text would tell a stranger who is
/// on the list.
///
/// The time of the answer must not tell it either: answer first, and send
/// the confirmation email after the answer (`ctx.wait_until` on a Worker),
/// so that every subscribe answers after the same work (one statement). A
/// small difference stays: the statement writes a row in some cases and
/// not in others, and the storage time of these differs.
pub const SUBSCRIBE_ANSWER: &str =
    "If this address is not on the list yet, we sent a link to confirm it.";

/// Every time that the host passes is Unix **seconds** below this value
/// (10^11, the year 5138). A value in milliseconds is above it and is
/// refused. On a Worker: `Math.floor(Date.now() / 1000)`.
pub const LATEST_UNIX_SECONDS: i64 = 100_000_000_000;

/// Errors of the crate. No variant carries a value, an address, a name, a
/// token or a key, so `Debug` and `Display` reveal none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The master key is not [`MASTER_KEY_BYTES`] bytes.
    InvalidKey,
    /// A time is negative or not below [`LATEST_UNIX_SECONDS`] (for example
    /// milliseconds).
    InvalidTime,
    /// A policy, a page size or a cursor is out of its range.
    InvalidPolicy,
    /// The list name is not 1 to [`MAX_LABEL_BYTES`] bytes of `[a-z0-9._-]`.
    InvalidList,
    /// `mail-delivery` does not accept the address as a recipient, or its
    /// local part is empty without the `+tag`.
    InvalidAddress,
    /// The name is longer than [`MAX_NAME_CHARS`] characters or breaks the
    /// rule for display text of `mail-delivery`.
    InvalidName,
    /// The consent version or the source is not 1 to [`MAX_LABEL_BYTES`]
    /// bytes of `[A-Za-z0-9._:-]`.
    InvalidLabel,
    /// A link token is missing, repeated, malformed, or its signature is
    /// wrong (another list, another id, another key).
    InvalidLink,
    /// A statement that changes a row was asked for a method other than
    /// `POST`: a `GET` changes nothing.
    NotPost,
    /// A URL, the brand or a text of the email breaks its rule.
    InvalidEmailInput,
    /// The operating-system random generator failed.
    Random,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidKey => "newsletter master key is not 32 bytes",
            Self::InvalidTime => "newsletter time is not unix seconds",
            Self::InvalidPolicy => "newsletter policy or page is out of range",
            Self::InvalidList => "newsletter list name is not valid",
            Self::InvalidAddress => "newsletter address is not valid",
            Self::InvalidName => "newsletter name is not valid",
            Self::InvalidLabel => "newsletter consent or source is not valid",
            Self::InvalidLink => "newsletter link is not valid",
            Self::NotPost => "newsletter change needs a POST",
            Self::InvalidEmailInput => "newsletter email input is not valid",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for Error {}

/// `Ok` when `now` is Unix seconds below [`LATEST_UNIX_SECONDS`].
pub(crate) fn check_time(now: i64) -> Result<(), Error> {
    if (0..LATEST_UNIX_SECONDS).contains(&now) {
        Ok(())
    } else {
        Err(Error::InvalidTime)
    }
}

/// `Ok` when `method` is `POST`.
pub(crate) fn check_post(method: &str) -> Result<(), Error> {
    if method == "POST" {
        Ok(())
    } else {
        Err(Error::NotPost)
    }
}
