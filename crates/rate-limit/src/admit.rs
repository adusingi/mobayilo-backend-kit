//! The order of the checks of one request, the counter port and the
//! outcomes.

use crate::key::{ClientKey, Key, NetworkKey, TokenKey};
use crate::level::{Level, Levels, OnFailure};

/// What a counter answers for one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// The key is within the limit of the level; the call was counted.
    Within,
    /// The key is over the limit of the level.
    Over,
    /// The counter did not answer (a missing binding, a runtime error).
    /// The adapter logs the cause; the level decides ([`OnFailure`]).
    Failed,
}

/// Counts one key at one level: the port to the host's counter, for
/// example the Cloudflare rate-limit binding (see the README).
#[expect(
    async_fn_in_trait,
    reason = "Workers futures are not Send; a host with a Send counter keeps Send, \
              because `admit` is generic over the concrete counter"
)]
pub trait Counter {
    /// Counts `key` at `level` and tells whether it is within the limit.
    async fn count(&self, level: &Level, key: Key<'_>) -> Count;
}

/// A request that may continue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admitted<T> {
    /// No token was presented.
    Anonymous,
    /// The token was found; the value that the lookup gave with it.
    Token(T),
}

/// A request that must stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denied<E> {
    /// Over a limit, or a counter failure at a level that refuses: answer
    /// `429 Too Many Requests` with `Retry-After`.
    Limited(Refusal),
    /// A token was presented and it is malformed, or the host did not
    /// find it: answer `401 Unauthorized`.
    UnknownToken,
    /// The token lookup failed; the host's own error.
    Lookup(E),
}

/// A refusal for a limit.
///
/// The counter tells only "within" or "over", so there is no "remaining"
/// number and no exact reset time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    level: &'static str,
    retry_after: u32,
}

impl Refusal {
    /// The name of the level that refused.
    #[must_use]
    pub const fn level(&self) -> &'static str {
        self.level
    }

    /// The seconds for the `Retry-After` header: the period of the level,
    /// the longest wait until a new period starts.
    #[must_use]
    pub const fn retry_after_secs(&self) -> u32 {
        self.retry_after
    }
}

/// Runs the checks of one request in this order:
///
/// 1. `client` at `levels.outer`. A refusal stops here: `lookup` does not
///    run, so a refused request costs no database read.
/// 2. `presented` is `Ok(None)` (no token): `client` at
///    `levels.anonymous`.
/// 3. `presented` is `Err(_)` (a token of the wrong shape, or two
///    different tokens): [`Denied::UnknownToken`]. Only the outer level
///    counted it, so a flood of malformed tokens is limited there.
/// 4. `presented` is `Ok(Some(token))`: `lookup(token)`.
///    `Ok(Some((key, value)))`: `key` at `levels.token`, then
///    [`Admitted::Token`] with `value`. `Ok(None)`:
///    [`Denied::UnknownToken`]; the anonymous level is never used for a
///    presented token. `Err(e)`: [`Denied::Lookup`].
///
/// `presented` is what the host parser of the request headers gave, as it
/// gave it (for example `TokenFormat::from_headers` of `api-tokens`): the
/// crate never sees the text of a token. Pass the parse result itself,
/// not an `Ok` built after a `?`, so that a malformed token still counts at
/// the outer level. The parse error is dropped: the answer is one 401.
///
/// A [`Count::Failed`] continues or refuses as the level says
/// ([`OnFailure`]).
///
/// # Errors
///
/// [`Denied`] when the request must stop.
pub async fn admit<C, P, F, T, E, L>(
    counter: &C,
    levels: &Levels,
    client: &ClientKey,
    presented: Result<Option<P>, F>,
    lookup: L,
) -> Result<Admitted<T>, Denied<E>>
where
    C: Counter + ?Sized,
    L: AsyncFnOnce(P) -> Result<Option<(TokenKey, T)>, E>,
{
    check(counter, &levels.outer, Key::Client(client))
        .await
        .map_err(Denied::Limited)?;
    let token = match presented {
        Ok(Some(token)) => token,
        Ok(None) => {
            check(counter, &levels.anonymous, Key::Client(client))
                .await
                .map_err(Denied::Limited)?;
            return Ok(Admitted::Anonymous);
        }
        Err(_) => return Err(Denied::UnknownToken),
    };
    let Some((key, value)) = lookup(token).await.map_err(Denied::Lookup)? else {
        return Err(Denied::UnknownToken);
    };
    check(counter, &levels.token, Key::Token(&key))
        .await
        .map_err(Denied::Limited)?;
    Ok(Admitted::Token(value))
}

/// Counts `client` at `level`, for a route with one limit and no token,
/// for example a web page or the sign-in form. A [`Count::Failed`]
/// continues or refuses as the level says ([`OnFailure`]).
///
/// Use [`admit`] instead on a route that accepts a token: it keeps the
/// outer level before the lookup and never counts a presented token as
/// anonymous.
///
/// # Errors
///
/// [`Refusal`] when the request must stop.
pub async fn check_client<C>(counter: &C, level: &Level, client: &ClientKey) -> Result<(), Refusal>
where
    C: Counter + ?Sized,
{
    check(counter, level, Key::Client(client)).await
}

/// Counts `network` at `level`, for a limit of a whole network next to
/// the limit of the client (for example 5 a minute per client and 20 per
/// network). The same failure rule as [`check_client`]: a
/// [`Count::Failed`] continues or refuses as the level says
/// ([`OnFailure`]).
///
/// # Errors
///
/// [`Refusal`] when the request must stop.
pub async fn check_network<C>(
    counter: &C,
    level: &Level,
    network: &NetworkKey,
) -> Result<(), Refusal>
where
    C: Counter + ?Sized,
{
    check(counter, level, Key::Network(network)).await
}

/// Counts `key` at `level`; `Err` when the request must stop. The one
/// failure rule of the crate.
async fn check<C>(counter: &C, level: &Level, key: Key<'_>) -> Result<(), Refusal>
where
    C: Counter + ?Sized,
{
    let refused = match counter.count(level, key).await {
        Count::Within => false,
        Count::Over => true,
        Count::Failed => level.on_failure() == OnFailure::Refuse,
    };
    if refused {
        return Err(Refusal {
            level: level.name(),
            retry_after: level.period().seconds(),
        });
    }
    Ok(())
}
