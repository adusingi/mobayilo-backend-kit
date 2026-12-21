//! Browser-facing helpers: the cookie headers of the sign-in flow and the
//! same-origin check of its forms.

/// The pending-session cookie of the browser that asked for a code. The
/// `__Host-` prefix makes the browser refuse it unless it is `Secure`, has
/// `Path=/` and no `Domain`, so a sibling subdomain cannot set or toss it.
pub const PENDING_COOKIE: &str = "__Host-sign-in-pending";

/// The name prefix of the one-time nonce cookie of a link confirm page;
/// the challenge id follows it, so each challenge has its own cookie (see
/// [`crate::sql::OpenConfirm::set_cookie`]). The crate makes and reads the
/// name itself.
pub const CONFIRM_COOKIE_PREFIX: &str = "__Host-sign-in-confirm-";

/// The largest confirm `POST` body that [`crate::sql::LinkConfirmation::from_post`]
/// reads (review 12, N2): its four fields need about 1 KB. Check
/// `Content-Length` against it before you read the body.
pub const MAX_CONFIRM_FORM_BYTES: usize = 4 * 1024;

/// The largest `Cookie` header that [`crate::sql::LinkConfirmation::from_post`]
/// reads (review 12, N2). Larger: the request is refused.
pub const MAX_COOKIE_HEADER_BYTES: usize = 32 * 1024;

/// A `Set-Cookie` value for one of the cookies above:
/// `<name>=<value>; Path=/; Max-Age=<n>; Secure; HttpOnly; SameSite=Lax`.
/// `SameSite=Lax` keeps the cookie off cross-site `POST` requests, which is
/// what stops login CSRF on the confirm page. `value` is a token of this
/// crate (lowercase hexadecimal); a negative `max_age_seconds` is 0.
pub fn set_cookie(name: &str, value: &str, max_age_seconds: i64) -> String {
    format!(
        "{name}={value}; Path=/; Max-Age={}; Secure; HttpOnly; SameSite=Lax",
        max_age_seconds.max(0)
    )
}

/// A `Set-Cookie` value that deletes the cookie `name`.
pub fn clear_cookie(name: &str) -> String {
    set_cookie(name, "", 0)
}

/// Whether a state-changing request (the issue form, the confirm `POST`,
/// sign-out) comes from this site. Pass the `Sec-Fetch-Site` and `Origin`
/// request headers as the browser sent them, and the site's own origin, for
/// example `https://example.com`.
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
