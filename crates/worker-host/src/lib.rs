//! The connections of a Cloudflare Worker for the logic crates of this
//! repository. A logic crate gives a statement, a limit, a request or a
//! decision; this crate runs it with the `worker` crate. So each product
//! has no copy of these parts.
//!
//! Each logic crate has a cargo feature of the same name, all off by
//! default. `stripe-protocol` is the one for both payment crates, and `d1`
//! is for the statements of the product itself.
//!
//! Modules: `d1` runs statements, `limits` counts with the rate-limit
//! bindings, `surface` turns requests and responses into the ones of
//! `agent-surface`, `caller` decides who sends a request, and `mail` sends
//! one prepared email. `body` reads a body up to a limit, `error` holds the
//! one error type.
//!
//! Log lines and errors name a step, never a value.

#[cfg(any(feature = "agent-surface", feature = "mail-delivery"))]
mod body;
#[cfg(all(
    feature = "agent-surface",
    feature = "api-tokens",
    feature = "rate-limit"
))]
pub mod caller;
#[cfg(feature = "d1")]
pub mod d1;
mod error;
#[cfg(feature = "rate-limit")]
pub mod limits;
#[cfg(feature = "mail-delivery")]
pub mod mail;
#[cfg(feature = "agent-surface")]
pub mod surface;

pub use error::Error;

/// Unix seconds from the clock of the Worker, as every crate of this
/// repository wants them (`Date.now()` is milliseconds).
pub fn now() -> i64 {
    (worker::js_sys::Date::now() / 1000.0).floor() as i64
}

/// The method exactly as the client sent it. `worker::Request::method` turns
/// a method that it does not know into `GET`, so it is not the real one.
pub fn method(req: &worker::Request) -> String {
    req.inner().method()
}

/// The address of the client: the header `CF-Connecting-IP`, which the edge
/// of Cloudflare sets. No other header is read, because a client can write
/// it. `None`: there is no such header. `ClientKey` and `NetworkKey` of
/// `rate-limit` then give the one key that all such requests share, so they
/// are limited together and never run without a limit.
pub fn client_address(req: &worker::Request) -> Option<String> {
    req.headers().get("cf-connecting-ip").ok().flatten()
}
