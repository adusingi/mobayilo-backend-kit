//! Reads the token of a request from `Authorization: Bearer` (RFC 6750,
//! section 2.1) or `X-API-Key`.

use crate::digest::PresentedToken;
use crate::{Error, TokenFormat};

impl TokenFormat {
    /// The token of a request, from the raw values of its `Authorization`
    /// and `X-API-Key` headers (`None`: the header is absent).
    ///
    /// - `Ok(None)`: no token. Neither header is present, or
    ///   `Authorization` has another scheme (for example `Basic`) and there
    ///   is no `X-API-Key`.
    /// - `Authorization`: the scheme `Bearer` (any case, RFC 9110 section
    ///   11.1), one or more spaces, then the token.
    /// - Both headers with the same token: one token. Two different tokens:
    ///   [`Error::TwoTokens`].
    /// - A `Bearer` with no token, an empty `X-API-Key`, or a token of the
    ///   wrong shape: [`Error::MalformedToken`]. A header that the platform
    ///   joined from two lines (`a, b`) has the wrong shape too.
    pub fn from_headers(
        &self,
        authorization: Option<&str>,
        x_api_key: Option<&str>,
    ) -> Result<Option<PresentedToken>, Error> {
        let bearer = authorization.and_then(bearer_token);
        let bearer = bearer.map(|token| self.parse(token?)).transpose()?;
        let key = x_api_key.map(|token| self.parse(token)).transpose()?;
        match (bearer, key) {
            (Some(bearer), Some(key)) if !bearer.matches(&key.digest) => Err(Error::TwoTokens),
            (Some(token), _) | (None, Some(token)) => Ok(Some(token)),
            (None, None) => Ok(None),
        }
    }
}

/// The token of an `Authorization` value. `None`: another scheme.
/// `Some(Err)`: the `Bearer` scheme with no token. The scheme ends at the
/// first space or tab; only spaces may follow it (RFC 6750: `1*SP`), so a
/// tab stays in the token and fails its shape check.
fn bearer_token(value: &str) -> Option<Result<&str, Error>> {
    let (scheme, rest) = value.split_at(value.find([' ', '\t']).unwrap_or(value.len()));
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = rest.trim_start_matches(' ');
    Some(if token.is_empty() {
        Err(Error::MalformedToken)
    } else {
        Ok(token)
    })
}
