//! The confirm step of a link: a one-time nonce binds the `POST` to the
//! `GET` of the same browser (review 08, finding A1). The crate reads the
//! query string, the form body and the `Cookie` header itself, and each
//! step checks its method (review 10, finding L3).

use super::{Statement, Value};
use crate::random::{TOKEN_HEX, generate_secret_hex, valid_identifier};
use crate::request::{cookie, fields, urlencoded};
use crate::web::{
    CONFIRM_COOKIE_PREFIX, MAX_CONFIRM_FORM_BYTES, MAX_COOKIE_HEADER_BYTES, clear_cookie,
    set_cookie,
};
use crate::{Error, MAX_CHALLENGE_LIFETIME, csrf_matches, session_digest};

/// The confirm page (`GET`): stores the SHA-256 of a fresh one-time nonce
/// on the challenge and returns the principal to show, while the link can
/// still be used. It needs the whole link: the challenge is found by its
/// id **and** the SHA-256 of its token, so someone who has only the id
/// cannot open the page, see the principal or replace the nonce. A later
/// `GET` of the same link replaces the nonce, so only the newest confirm
/// page of a link works. It reads no proof digest and compares nothing.
/// `?1` app, `?2` purpose, `?3` identifier, `?4` now, `?5` nonce digest,
/// `?6` SHA-256 of the link token.
/// Returns `principal` and `expires_at` (for
/// [`OpenConfirm::set_cookie`]); no row: show the neutral "this link no
/// longer works" page.
pub const OPEN_CONFIRM: &str = "UPDATE passwordless_challenges SET confirm_digest = ?5 \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND link_lookup = ?6 \
AND consumed_at IS NULL AND expires_at > ?4 AND link_attempts < link_attempt_limit \
RETURNING principal, expires_at";

/// The name of the confirm cookie of one challenge: one cookie per
/// challenge (review 10, N5), so two open links do not break each other.
/// `identifier` has passed [`valid_identifier`] (hexadecimal and `-`).
fn cookie_name(identifier: &str) -> String {
    format!("{CONFIRM_COOKIE_PREFIX}{identifier}")
}

/// One confirm page: the statement, the nonce for its cookie and its form,
/// and the link fields of the form. Deliberately without `Debug` and
/// `Clone`.
pub struct OpenConfirm<'a> {
    app: &'a str,
    purpose: &'a str,
    identifier: String,
    token: String,
    now: i64,
    nonce: String,
    digest: [u8; 32],
    lookup: [u8; 32],
}

impl OpenConfirm<'_> {
    /// [`OPEN_CONFIRM`] with its parameters; run it as ONE statement.
    pub fn statement(&self) -> Statement<'_> {
        Statement::new(
            OPEN_CONFIRM,
            vec![
                Value::Text(self.app),
                Value::Text(self.purpose),
                Value::Text(&self.identifier),
                Value::Integer(self.now),
                Value::Blob(&self.digest),
                Value::Blob(&self.lookup),
            ],
        )
    }

    /// The challenge id: the hidden form field `id`.
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The link token: the hidden form field `token`. Never log it.
    pub fn link_token(&self) -> &str {
        &self.token
    }

    /// The nonce: the hidden form field `nonce`.
    pub fn nonce(&self) -> &str {
        &self.nonce
    }

    /// The `Set-Cookie` value of this challenge's confirm cookie
    /// ([`CONFIRM_COOKIE_PREFIX`] and the id) with the same nonce. Send it
    /// on the confirm page only when the statement returned a row, and pass
    /// that row's `expires_at`: the cookie lives as long as its challenge
    /// (review 12, N5), from `now` to `expires_at`, at most
    /// [`MAX_CHALLENGE_LIFETIME`].
    pub fn set_cookie(&self, expires_at: i64) -> String {
        let longest = MAX_CHALLENGE_LIFETIME.as_secs() as i64;
        let lifetime = expires_at.saturating_sub(self.now).clamp(0, longest);
        set_cookie(&cookie_name(&self.identifier), &self.nonce, lifetime)
    }
}

/// The confirm page of the link `/…?id=<identifier>&token=<token>` (see
/// [`OPEN_CONFIRM`]). Pass the request method and the raw query string
/// (with or without its `?`); `now` is in Unix seconds.
///
/// Only a `GET` opens the page: the `POST` handler cannot open it again
/// (and so cannot make a nonce that the attacker's `POST` would match).
/// A method other than `GET`, a missing or repeated field, or an id that is
/// not a challenge id: [`Error::InvalidRequest`]; show the neutral page.
pub fn open_confirm<'a>(
    app: &'a str,
    purpose: &'a str,
    method: &str,
    query: &str,
    now: i64,
) -> Result<OpenConfirm<'a>, Error> {
    crate::issue::validate_now(now)?;
    if method != "GET" {
        return Err(Error::InvalidRequest);
    }
    let [identifier, token] = fields(query, ["id", "token"]).ok_or(Error::InvalidRequest)?;
    if !valid_identifier(&identifier) {
        return Err(Error::InvalidRequest);
    }
    let nonce = generate_secret_hex()?;
    Ok(OpenConfirm {
        app,
        purpose,
        lookup: session_digest(&token),
        digest: session_digest(&nonce),
        identifier,
        token,
        now,
        nonce,
    })
}

/// The nonce of the confirm cookie, read from the `Cookie` header only.
struct CookieNonce(Option<String>);

/// The nonce of the form field `nonce`, read from the form body only.
struct FormNonce(String);

impl CookieNonce {
    fn read(header: Option<&str>, identifier: &str) -> Self {
        let name = cookie_name(identifier);
        Self(
            header
                .and_then(|header| cookie(header, &name))
                .map(str::to_owned),
        )
    }

    /// The digest to bind into the link reservation: only when this cookie
    /// is a nonce and the form carries the same one (constant time).
    fn bind(&self, form: &FormNonce) -> Option<[u8; 32]> {
        let nonce = self.0.as_deref()?;
        let matches = nonce.len() == TOKEN_HEX && csrf_matches(nonce.as_bytes(), form.0.as_bytes());
        matches.then(|| session_digest(nonce))
    }
}

/// What the confirm `POST` carried: the link and the principal that the
/// page showed, and the digest of the nonce when the confirm cookie of this
/// challenge and the form field `nonce` match. Deliberately without
/// `Debug` and `Clone`.
///
/// Otherwise a value that never matches is bound into
/// [`super::RESERVE_LINK_ATTEMPT`], so a `POST` without the nonce of the
/// newest confirm page of this browser reserves nothing: a cross-site
/// `POST` does not carry the `SameSite=Lax` cookie, and a page of another
/// site cannot read the form.
pub struct LinkConfirmation {
    pub(crate) identifier: String,
    pub(crate) token: String,
    pub(crate) shown_principal: String,
    pub(crate) confirm_digest: Option<[u8; 32]>,
}

impl LinkConfirmation {
    /// Reads the confirm `POST`: the request method, the raw `Cookie`
    /// request header (`None` when absent) and the raw form body with the
    /// fields `id`, `token`, `principal` and `nonce`. The cookie nonce comes
    /// only from the header and the form nonce only from the body.
    ///
    /// A method other than `POST`, a body above [`MAX_CONFIRM_FORM_BYTES`]
    /// or with a byte that a urlencoded form serializer never sends (a raw
    /// `;`, space, CR or LF), a `Cookie` header above
    /// [`MAX_COOKIE_HEADER_BYTES`], a missing or repeated field, an id that
    /// is not a challenge id, or a principal that is not 1 to 255 visible
    /// ASCII bytes: [`Error::InvalidRequest`]; give the neutral refusal. A
    /// `Cookie` header with a control byte binds no nonce.
    pub fn from_post(
        method: &str,
        cookie_header: Option<&str>,
        form_body: &str,
    ) -> Result<Self, Error> {
        let too_large = form_body.len() > MAX_CONFIRM_FORM_BYTES
            || cookie_header.is_some_and(|header| header.len() > MAX_COOKIE_HEADER_BYTES);
        if method != "POST" || too_large || !urlencoded(form_body) {
            return Err(Error::InvalidRequest);
        }
        let names = ["id", "token", "principal", "nonce"];
        let [identifier, token, shown_principal, nonce] =
            fields(form_body, names).ok_or(Error::InvalidRequest)?;
        let valid =
            valid_identifier(&identifier) && crate::issue::validate_scope(&shown_principal).is_ok();
        if !valid {
            return Err(Error::InvalidRequest);
        }
        let cookie = CookieNonce::read(cookie_header, &identifier);
        let confirm_digest = cookie.bind(&FormNonce(nonce));
        Ok(Self {
            identifier,
            token,
            shown_principal,
            confirm_digest,
        })
    }

    /// The `Set-Cookie` value that deletes this challenge's confirm cookie;
    /// send it with the reply to the `POST`.
    pub fn clear_cookie(&self) -> String {
        clear_cookie(&cookie_name(&self.identifier))
    }
}
