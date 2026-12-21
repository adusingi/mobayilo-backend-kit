//! The confirm step of a link: a one-time nonce binds the `POST` to the
//! `GET` of the same browser (review 08, finding A1).

use super::{Statement, Value};
use crate::random::{TOKEN_HEX, generate_secret_hex};
use crate::web::{CONFIRM_COOKIE, set_cookie};
use crate::{DEFAULT_LIFETIME, Error, csrf_matches, session_digest};

/// The confirm page (`GET`): stores the SHA-256 of a fresh one-time nonce
/// on the challenge and returns the principal to show, while the link can
/// still be used. It needs the whole link: the challenge is found by its
/// id **and** the SHA-256 of its token, so someone who has only the id
/// cannot open the page, see the principal or replace the nonce. A later
/// `GET` of the same link replaces the nonce, so only the newest confirm
/// page works. It reads no proof digest and compares nothing.
/// `?1` app, `?2` purpose, `?3` identifier, `?4` now, `?5` nonce digest,
/// `?6` SHA-256 of the link token.
/// Returns `principal`; no row: show the neutral "this link no longer
/// works" page.
pub const OPEN_CONFIRM: &str = "UPDATE passwordless_challenges SET confirm_digest = ?5 \
WHERE app = ?1 AND purpose = ?2 AND identifier = ?3 AND link_lookup = ?6 \
AND consumed_at IS NULL AND expires_at > ?4 AND link_attempts < link_attempt_limit \
RETURNING principal";

/// One confirm page: the statement, and the nonce for its cookie and its
/// form. Deliberately without `Debug` and `Clone`.
pub struct OpenConfirm<'a> {
    app: &'a str,
    purpose: &'a str,
    identifier: &'a str,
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
                Value::Text(self.identifier),
                Value::Integer(self.now),
                Value::Blob(&self.digest),
                Value::Blob(&self.lookup),
            ],
        )
    }

    /// The nonce: put it in the hidden form field `nonce` of the page.
    pub fn nonce(&self) -> &str {
        &self.nonce
    }

    /// The `Set-Cookie` value of [`CONFIRM_COOKIE`] with the same nonce.
    /// Send it on the confirm page only when the statement returned a row.
    pub fn set_cookie(&self) -> String {
        set_cookie(
            CONFIRM_COOKIE,
            &self.nonce,
            DEFAULT_LIFETIME.as_secs() as i64,
        )
    }
}

/// The confirm page of the link `?id=<identifier>&token=<token>` (see
/// [`OPEN_CONFIRM`]). `now` is in Unix seconds.
pub fn open_confirm<'a>(
    app: &'a str,
    purpose: &'a str,
    identifier: &'a str,
    token: &str,
    now: i64,
) -> Result<OpenConfirm<'a>, Error> {
    crate::issue::validate_now(now)?;
    let nonce = generate_secret_hex()?;
    let digest = session_digest(&nonce);
    Ok(OpenConfirm {
        app,
        purpose,
        identifier,
        now,
        nonce,
        digest,
        lookup: session_digest(token),
    })
}

/// What the confirm `POST` carried: the link, the principal that the page
/// showed, and the nonce twice — from the [`CONFIRM_COOKIE`] cookie and
/// from the form. Deliberately without `Debug` and `Clone`.
///
/// The two nonces are compared in constant time. Only when they match is
/// the digest of the cookie's nonce bound into
/// [`super::RESERVE_LINK_ATTEMPT`]; otherwise a value that never matches is
/// bound. So a `POST` without the nonce of the newest confirm page of this
/// browser reserves nothing: a cross-site `POST` does not carry the
/// `SameSite=Lax` cookie, and a page of another site cannot read the form.
pub struct LinkConfirmation<'a> {
    pub(crate) identifier: &'a str,
    pub(crate) token: &'a str,
    pub(crate) shown_principal: &'a str,
    pub(crate) confirm_digest: Option<[u8; 32]>,
}

impl<'a> LinkConfirmation<'a> {
    /// `identifier` and `token` from the link (hidden form fields),
    /// `shown_principal` from the form, `cookie_nonce` from the
    /// [`CONFIRM_COOKIE`] cookie (`""` when it is absent) and `form_nonce`
    /// from the form field `nonce`.
    pub fn new(
        identifier: &'a str,
        token: &'a str,
        shown_principal: &'a str,
        cookie_nonce: &str,
        form_nonce: &str,
    ) -> Self {
        let matches = cookie_nonce.len() == TOKEN_HEX
            && csrf_matches(cookie_nonce.as_bytes(), form_nonce.as_bytes());
        Self {
            identifier,
            token,
            shown_principal,
            confirm_digest: matches.then(|| session_digest(cookie_nonce)),
        }
    }
}
