//! A level: one limit for one kind of caller, and what a counter failure
//! means at that level.

/// The period of a level. The Cloudflare rate-limit binding accepts only
/// 10 and 60 seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// 10 seconds.
    Ten,
    /// 60 seconds.
    Sixty,
}

impl Period {
    /// The period in seconds.
    #[must_use]
    pub const fn seconds(self) -> u32 {
        match self {
            Self::Ten => 10,
            Self::Sixty => 60,
        }
    }
}

/// What a counter failure means at a level. There is no default: the host
/// chooses for each level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFailure {
    /// Let the request continue (the limit is off while the counter fails).
    Allow,
    /// Refuse the request, as if it were over the limit.
    Refuse,
}

/// One limit: at most `limit` requests per `period` for one key.
///
/// The counter enforces the limit; the crate uses the period for
/// `Retry-After`. With the Cloudflare binding, `limit` and `period` must
/// be the `simple.limit` and `simple.period` of the binding named `name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    name: &'static str,
    limit: u32,
    period: Period,
    on_failure: OnFailure,
}

impl Level {
    /// A level. Usable in a `const`, so a wrong level stops the build.
    ///
    /// # Panics
    ///
    /// If `name` is empty or `limit` is zero.
    #[must_use]
    pub const fn new(
        name: &'static str,
        limit: u32,
        period: Period,
        on_failure: OnFailure,
    ) -> Self {
        assert!(!name.is_empty(), "a level needs a name");
        assert!(limit > 0, "a level needs a limit above zero");
        Self {
            name,
            limit,
            period,
            on_failure,
        }
    }

    /// The name, for example the name of the binding that counts it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The most requests per period.
    #[must_use]
    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// The period.
    #[must_use]
    pub const fn period(&self) -> Period {
        self.period
    }

    /// What a counter failure means at this level.
    #[must_use]
    pub const fn on_failure(&self) -> OnFailure {
        self.on_failure
    }
}

/// The three levels of [`admit`](crate::admit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Levels {
    /// Every request, per client, before anything else.
    pub outer: Level,
    /// A request without a token, per client.
    pub anonymous: Level,
    /// A request with a token that the host found, per token.
    pub token: Level,
}
