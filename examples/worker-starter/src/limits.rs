//! The adapter of `rate-limit` over the Cloudflare rate-limit bindings
//! (rate-limit README, "Use it in a Worker with D1", step 3), and the
//! minute limits of the contact form and of the newsletter form.

use rate_limit::{Count, Counter, Key, Level, NetworkKey, OnFailure, Period};
use std::cell::Cell;
use worker::Env;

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
/// in 60 seconds (binding `RATE_LIMIT_NEWSLETTER_NETWORK`): one /48 holds
/// 65 536 clients of [`NEWSLETTER_MINUTE`].
pub const NEWSLETTER_NETWORK_MINUTE: Level = Level::new(
    "RATE_LIMIT_NEWSLETTER_NETWORK",
    20,
    Period::Sixty,
    OnFailure::Refuse,
);

/// Counts each level with the rate-limit binding of the same name, and
/// remembers a failure of the counter, so that the page can tell "too
/// many messages" from "not available" (a `rate_limit::Refusal` is the
/// same for both).
pub struct Bindings<'a> {
    env: &'a Env,
    failed: Cell<bool>,
}

impl<'a> Bindings<'a> {
    /// The bindings of `env`, with no failure yet.
    pub fn new(env: &'a Env) -> Self {
        Self {
            env,
            failed: Cell::new(false),
        }
    }

    /// Whether a count failed (no binding, or an error of the binding).
    pub fn failed(&self) -> bool {
        self.failed.get()
    }

    /// Counts `network` at `level`; `true` when the request must stop. The
    /// same failure rule as `rate_limit::check_client`: `rate-limit` 0.4
    /// has no `Key` for a `NetworkKey`, so this count calls the binding
    /// itself.
    pub async fn network_refused(&self, level: &Level, network: &NetworkKey) -> bool {
        match self.count_text(level, network.as_str()).await {
            Count::Within => false,
            Count::Over => true,
            Count::Failed => level.on_failure() == OnFailure::Refuse,
        }
    }

    /// One count of the binding of `level` for the key text `key`.
    async fn count_text(&self, level: &Level, key: &str) -> Count {
        let Ok(binding) = self.env.rate_limiter(level.name()) else {
            worker::console_error!("rate limit: no binding {}", level.name());
            self.failed.set(true);
            return Count::Failed;
        };
        match binding.limit(key.to_owned()).await {
            Ok(outcome) if outcome.success => Count::Within,
            Ok(_) => Count::Over,
            Err(_) => {
                worker::console_error!("rate limit: {} failed", level.name());
                self.failed.set(true);
                Count::Failed
            }
        }
    }
}

impl Counter for Bindings<'_> {
    async fn count(&self, level: &Level, key: Key<'_>) -> Count {
        self.count_text(level, key.as_str()).await
    }
}
