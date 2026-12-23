//! `POST /sign-in`: issue one challenge and send the email
//! (passwordless-auth README, steps 4 and 5).

use super::{Ctx, now};
use crate::config::PURPOSE;
use crate::http::{cookie, form, page, redirect, same_origin, with_cookies};
use crate::mail::{SignInMail, send_sign_in, valid_recipient};
use crate::store::{WithCode, batch, batch_rows};
use crate::{http, pages};
use mail_delivery::DeliveryOutcome;
use passwordless_auth::sql::{self, SendSubject};
use passwordless_auth::{
    ChallengePolicy, PENDING_COOKIE, SendDecision, SendLimits, SendRefusal, issue, session_digest,
};
use rate_limit::{ClientKey, NetworkKey};
use worker::{Request, Response, Result};

/// Issues a challenge for the posted address and emails it.
pub async fn post(ctx: &Ctx, req: &mut Request) -> Result<Response> {
    let config = &ctx.config;
    let brand = config.brand.as_str();
    if !same_origin(req, &config.origin) {
        return page(
            403,
            pages::notice(brand, "Refused", "This form must come from this site."),
            None,
        );
    }
    // Fail closed before anything is stored: no provider, no challenge.
    if !config.mail.is_configured() {
        let text = "Email is not configured, so nobody can sign in. Set a mail provider.";
        return page(503, pages::notice(brand, "Email unavailable", text), None);
    }
    let Some([email]) = form(req, ["email"]).await else {
        return page(
            400,
            pages::notice(brand, "Bad request", "The form is not valid."),
            None,
        );
    };
    let address = email.trim().to_lowercase();
    if !valid_recipient(&address) {
        return page(
            400,
            pages::notice(brand, "Check the address", "Enter a valid email address."),
            None,
        );
    }
    let now = now();
    let keys = &config.keys;
    let new = issue(
        keys,
        ChallengePolicy::default(),
        &config.app,
        &address,
        PURPOSE,
        now,
    )
    .map_err(|e| e.to_string())?;
    let address_digest = keys.limit_subject(&config.app, "address", &address);
    // The client of the send limits: `CF-Connecting-IP`, an IPv6 address
    // cut to its /64, one shared client without the header (stricter). Its
    // network: the IPv6 /48, or the IPv4 address.
    let address_header = http::header(req, "cf-connecting-ip");
    let client = ClientKey::from_address(address_header.as_deref());
    let client_digest = keys.limit_subject(&config.app, "client", client.as_str());
    let network = NetworkKey::from_address(address_header.as_deref());
    let network_digest = keys.limit_subject(&config.app, "network", network.as_str());
    let previous = cookie(req, PENDING_COOKIE).map(|token| session_digest(&token));
    let subject = SendSubject {
        limits: SendLimits::default(),
        address_digest: &address_digest,
        client_digest: &client_digest,
        network_digest: &network_digest,
    };
    let stored = batch(
        &ctx.db,
        &sql::issue(new.record(), &subject, previous.as_ref()),
    )
    .await
    .and_then(|results| batch_rows::<WithCode>(&results, 0))
    .map(|rows| {
        rows.into_iter()
            .map(|row| row.with_code)
            .collect::<Vec<_>>()
    });
    let delivery = match new.decide(stored.as_deref().map_err(|_| ())) {
        SendDecision::Send(delivery) => delivery,
        // A limit is reached: send nothing, show the same neutral page.
        SendDecision::Refuse(SendRefusal::LimitReached) => return redirect("/sign-in/code"),
        // The limiter failed (storage error, or an unexpected result; for example
        // migration 0002 not applied). It does not depend on the address, so the
        // 503 page shows nothing about an account; the log line has no value.
        SendDecision::Refuse(SendRefusal::LimiterUnavailable) => {
            worker::console_error!("send limit: storage failed");
            let text = "Email is unavailable. Try again in a few minutes.";
            return page(503, pages::notice(brand, "Email unavailable", text), None);
        }
    };
    let record = delivery.record();
    let link = format!(
        "{}/sign-in/link?id={}&token={}",
        config.origin,
        record.identifier(),
        delivery.secrets().link_token()
    );
    let mail = SignInMail {
        identifier: record.identifier(),
        recipient: &address,
        brand,
        origin: &config.origin,
        link: &link,
        code: delivery.secrets().code(),
        expires_seconds: u32::try_from(record.expires_at() - record.issued_at()).unwrap_or(0),
    };
    match send_sign_in(&config.mail, &mail).await {
        DeliveryOutcome::Accepted { .. } => {
            with_cookies(redirect("/sign-in/code")?, &[delivery.pending_cookie()])
        }
        // Never resend in a loop; the user asks again.
        DeliveryOutcome::Rejected { .. } => {
            let text = "The sign-in email could not be sent. Try again in a few minutes.";
            page(503, pages::notice(brand, "Email unavailable", text), None)
        }
        // A timeout or an unclear answer: the email can still arrive.
        DeliveryOutcome::Unknown { .. } => {
            let text = "We could not confirm that the sign-in email was sent. If it \
                arrives, open its link. If it does not arrive, ask for a new one in a few minutes.";
            page(503, pages::notice(brand, "Email not confirmed", text), None)
        }
    }
}
