//! The minute limits of the contact form and of the newsletter form.
//! `worker_host::limits::Bindings` counts them with the rate-limit bindings.

use rate_limit::{Level, OnFailure, Period};

/// At most 5 contact posts per client in 60 seconds, counted before the
/// body is read (binding `RATE_LIMIT_CONTACT` in `wrangler.jsonc`). It
/// bounds the D1 rows that one address can make the form read. A counter
/// failure closes the form (`Refuse`, answered 503): the daily limits cost
/// D1 rows on each post, so the form never runs without this limit.
pub const CONTACT_MINUTE: Level =
    Level::new("RATE_LIMIT_CONTACT", 5, Period::Sixty, OnFailure::Refuse);

/// At most 5 subscribes per client in 60 seconds (binding
/// `RATE_LIMIT_NEWSLETTER`), counted before the body is read. Each
/// subscribe can send an email to an address that the visitor chose, so a
/// counter failure closes the form (`Refuse`).
pub const NEWSLETTER_MINUTE: Level =
    Level::new("RATE_LIMIT_NEWSLETTER", 5, Period::Sixty, OnFailure::Refuse);

/// At most 20 subscribes per network (the IPv6 /48, or the IPv4 address)
/// in 60 seconds (binding `RATE_LIMIT_NEWSLETTER_NETWORK`), counted with
/// `rate_limit::check_network` after the client: one /48 holds 65 536
/// clients of [`NEWSLETTER_MINUTE`].
pub const NEWSLETTER_NETWORK_MINUTE: Level = Level::new(
    "RATE_LIMIT_NEWSLETTER_NETWORK",
    20,
    Period::Sixty,
    OnFailure::Refuse,
);
