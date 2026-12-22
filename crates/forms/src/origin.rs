//! The checks of the request before its body is read: the same-origin
//! rule and the declared size.

use crate::{Form, Refusal};

/// The request headers that [`check_request`] reads, as the client sent
/// them.
#[derive(Clone, Copy, Debug, Default)]
pub struct RequestHeaders<'a> {
    /// `Sec-Fetch-Site`.
    pub sec_fetch_site: Option<&'a str>,
    /// `Origin`.
    pub origin: Option<&'a str>,
    /// `Content-Length`.
    pub content_length: Option<&'a str>,
}

/// Whether a form `POST` comes from this site: the rule of
/// `passwordless_auth::request_is_same_origin` (a test keeps the two
/// equal). `own_origin` is the site's own origin, for example
/// `https://example.com`, from the configuration, never from `Host`.
///
/// Refused: a `Sec-Fetch-Site` other than `same-origin` or `none`; an
/// `Origin` other than `own_origin` (also `null`); and a request with
/// neither header (every current browser sends one of them on a `POST`).
pub fn request_is_same_origin(
    sec_fetch_site: Option<&str>,
    origin: Option<&str>,
    own_origin: &str,
) -> bool {
    let site_ok = sec_fetch_site.is_none_or(|site| site == "same-origin" || site == "none");
    let origin_ok = origin.is_none_or(|origin| origin == own_origin);
    (sec_fetch_site.is_some() || origin.is_some()) && site_ok && origin_ok
}

/// The checks before the body is read, in order: the same origin, then
/// the declared size against [`Form::max_body_bytes`]. A request without
/// `Content-Length` is refused: every browser sends it with a form.
///
/// # Errors
///
/// [`Refusal::CrossSite`] or [`Refusal::TooLarge`].
pub fn check_request(
    form: &Form,
    headers: &RequestHeaders<'_>,
    own_origin: &str,
) -> Result<(), Refusal> {
    if !request_is_same_origin(headers.sec_fetch_site, headers.origin, own_origin) {
        return Err(Refusal::CrossSite);
    }
    let fits = headers
        .content_length
        .and_then(|value| value.trim().parse::<usize>().ok())
        .is_some_and(|length| length <= form.max_body_bytes());
    if fits { Ok(()) } else { Err(Refusal::TooLarge) }
}
