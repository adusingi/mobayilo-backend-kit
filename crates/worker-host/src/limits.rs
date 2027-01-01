//! Counts the levels of `rate-limit` with the rate-limit bindings.

use rate_limit::{Count, Counter, Key, Level, OnFailure};
use std::cell::Cell;
use worker::Env;

/// Counts each level with the rate-limit binding of the same name, and
/// remembers a failed count that refuses, so that the host can tell "too many
/// requests" from "not available": a `rate_limit::Refusal` is the same for
/// both. Make one for each request.
///
/// A binding that is missing is a failed count, never "within"; the
/// `OnFailure` of the level decides what it means. The log line has the name
/// of the level, never the key: an address is personal data.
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

    /// Whether a count failed (there is no binding, or it gave an error) at a
    /// level that refuses then. A level with `OnFailure::Allow` goes on, so a
    /// later refusal is "too many requests".
    pub fn failed(&self) -> bool {
        self.failed.get()
    }

    fn failure(&self, level: &Level) -> Count {
        if level.on_failure() == OnFailure::Refuse {
            self.failed.set(true);
        }
        Count::Failed
    }
}

impl Counter for Bindings<'_> {
    async fn count(&self, level: &Level, key: Key<'_>) -> Count {
        let Ok(binding) = self.env.rate_limiter(level.name()) else {
            worker::console_error!("rate limit: no binding {}", level.name());
            return self.failure(level);
        };
        match binding.limit(key.as_str().to_owned()).await {
            Ok(outcome) if outcome.success => Count::Within,
            Ok(_) => Count::Over,
            Err(_) => {
                worker::console_error!("rate limit: {} failed", level.name());
                self.failure(level)
            }
        }
    }
}
