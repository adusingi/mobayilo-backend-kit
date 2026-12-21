//! Native transport (feature `native`): one bounded POST to the configured
//! endpoint over rustls, with no proxy, redirect or retry.

#[cfg(test)]
use crate::MailConfig;
use crate::{
    DeliveryOutcome, InvalidInput, MAX_RESPONSE_BYTES, MailTransport, Message, PreparedRequest,
    UnknownReason,
};
use reqwest::header::{HeaderName, HeaderValue};
use std::fmt;
use std::time::Duration;

/// Host of [`crate::ZEPTOMAIL_ENDPOINT`]; tests resolve it to a local peer.
#[cfg(test)]
const API_HOST: &str = "api.zeptomail.com";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// Maximum duration of the native provider operation.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

/// Non-secret native client construction failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeInitError;

impl fmt::Display for NativeInitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("native mail transport unavailable")
    }
}

impl std::error::Error for NativeInitError {}

/// reqwest adapter for a [`MailTransport`]. Deliberately not `Debug`: the
/// client and transport retain the provider credential.
#[derive(Clone)]
pub struct NativeTransport {
    client: reqwest::Client,
    transport: MailTransport,
}

impl NativeTransport {
    /// Builds the client: rustls with the webpki roots, no proxy, no
    /// redirect, no retry, a 2-second connect timeout and an 8-second request
    /// timeout. It is HTTPS only unless the validated endpoint is `http` on a
    /// loopback host (a local Mailpit or test peer). A
    /// [`MailTransport::NotConfigured`] builds, and every send then fails
    /// with [`InvalidInput::NotConfigured`].
    pub fn new(transport: impl Into<MailTransport>) -> Result<Self, NativeInitError> {
        let transport = transport.into();
        let https_only = match &transport {
            MailTransport::ZeptoMail(config) => is_https(config.endpoint().as_str()),
            MailTransport::Mailpit(config) => is_https(config.send_url()),
            MailTransport::NotConfigured => true,
        };
        let client = build_client(reqwest::Client::builder(), REQUEST_TIMEOUT, https_only)?;
        Ok(Self { client, transport })
    }

    /// Makes at most one request. `remaining` is the host's admitted lifetime;
    /// zero is rejected before request construction or network activity.
    pub async fn send(
        &self,
        message: &Message,
        remaining: Duration,
    ) -> Result<DeliveryOutcome, InvalidInput> {
        if remaining.is_zero() {
            return Err(InvalidInput::Expired);
        }
        let prepared = self.transport.prepare(message)?;
        let operation = self.send_prepared(prepared);
        match tokio::time::timeout(remaining.min(REQUEST_TIMEOUT), operation).await {
            Ok(outcome) => Ok(outcome),
            Err(_) => Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::Timeout,
            }),
        }
    }

    async fn send_prepared(&self, prepared: PreparedRequest) -> DeliveryOutcome {
        let mut request = self.client.post(prepared.endpoint());
        for (name, value) in prepared.headers() {
            let Ok(mut value) = HeaderValue::from_str(value) else {
                return DeliveryOutcome::Unknown {
                    reason: UnknownReason::Network,
                };
            };
            value.set_sensitive(name == "authorization");
            request = request.header(HeaderName::from_static(name), value);
        }
        let response = match request.body(prepared.body().to_vec()).send().await {
            Ok(response) => response,
            Err(error) => {
                return DeliveryOutcome::Unknown {
                    reason: if error.is_timeout() {
                        UnknownReason::Timeout
                    } else {
                        UnknownReason::Network
                    },
                };
            }
        };
        let status = response.status().as_u16();
        let content_length = response.content_length();
        if content_length.is_some_and(|length| length > MAX_RESPONSE_BYTES as u64) {
            return DeliveryOutcome::Unknown {
                reason: UnknownReason::ResponseTooLarge,
            };
        }
        let mut body = Vec::new();
        let mut response = response;
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) if body.len() + chunk.len() <= MAX_RESPONSE_BYTES => {
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => return prepared.classify(status, content_length, &body),
                Ok(Some(_)) => {
                    return DeliveryOutcome::Unknown {
                        reason: UnknownReason::ResponseTooLarge,
                    };
                }
                Err(error) => {
                    return DeliveryOutcome::Unknown {
                        reason: if error.is_timeout() {
                            UnknownReason::Timeout
                        } else {
                            UnknownReason::Network
                        },
                    };
                }
            }
        }
    }

    #[cfg(test)]
    fn for_test_peer(
        config: MailConfig,
        peer: std::net::SocketAddr,
        root: Option<reqwest::Certificate>,
        timeout: Duration,
    ) -> Result<Self, NativeInitError> {
        assert!(peer.ip().is_loopback());
        assert!((Duration::from_millis(50)..=REQUEST_TIMEOUT).contains(&timeout));
        let mut builder = reqwest::Client::builder().resolve(API_HOST, peer);
        if let Some(root) = root {
            builder = builder.add_root_certificate(root);
        }
        let client = build_client(builder, timeout, true)?;
        Ok(Self {
            client,
            transport: config.into(),
        })
    }
}

/// True when the (already validated) URL uses `https`.
fn is_https(url: &str) -> bool {
    url.starts_with("https://")
}

fn build_client(
    builder: reqwest::ClientBuilder,
    timeout: Duration,
    https_only: bool,
) -> Result<reqwest::Client, NativeInitError> {
    builder
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .https_only(https_only)
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .timeout(timeout)
        .build()
        .map_err(|_| NativeInitError)
}

#[cfg(test)]
mod tests;
