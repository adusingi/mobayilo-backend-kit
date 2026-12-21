//! Native HTTPS transport (feature `native`): one bounded POST to the fixed
//! provider endpoint over rustls, with no proxy, redirect or retry.

use crate::{
    DeliveryOutcome, InvalidInput, MAX_RESPONSE_BYTES, MailConfig, Message, PreparedRequest,
    UnknownReason, classify_response,
};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use std::fmt;
use std::time::Duration;

/// Host of [`crate::PROVIDER_ENDPOINT`]; tests resolve it to a local peer.
#[cfg(test)]
const API_HOST: &str = "cpaas.zoho.com";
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

/// Fixed Zoho HTTPS adapter. Deliberately not `Debug`: the client and config
/// retain the provider credential.
#[derive(Clone)]
pub struct NativeTransport {
    client: reqwest::Client,
    config: MailConfig,
}

impl NativeTransport {
    /// Builds the HTTPS client: rustls with the webpki roots, HTTPS only, no
    /// proxy, no redirect, no retry, a 2-second connect timeout and an
    /// 8-second request timeout.
    pub fn new(config: MailConfig) -> Result<Self, NativeInitError> {
        let client = build_client(reqwest::Client::builder(), REQUEST_TIMEOUT)?;
        Ok(Self { client, config })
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
        let prepared = self.config.prepare(message)?;
        let operation = self.send_prepared(prepared);
        match tokio::time::timeout(remaining.min(REQUEST_TIMEOUT), operation).await {
            Ok(outcome) => Ok(outcome),
            Err(_) => Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::Timeout,
            }),
        }
    }

    async fn send_prepared(&self, prepared: PreparedRequest) -> DeliveryOutcome {
        let authorization = match HeaderValue::from_str(prepared.authorization()) {
            Ok(value) => value,
            Err(_) => {
                return DeliveryOutcome::Unknown {
                    reason: UnknownReason::Network,
                };
            }
        };
        let response = match self
            .client
            .post(prepared.endpoint())
            .header(AUTHORIZATION, authorization)
            .header(CONTENT_TYPE, "application/json")
            .body(prepared.body().to_vec())
            .send()
            .await
        {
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
                Ok(None) => return classify_response(status, content_length, &body),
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
        let client = build_client(builder, timeout)?;
        Ok(Self { client, config })
    }
}

fn build_client(
    builder: reqwest::ClientBuilder,
    timeout: Duration,
) -> Result<reqwest::Client, NativeInitError> {
    builder
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .https_only(true)
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .timeout(timeout)
        .build()
        .map_err(|_| NativeInitError)
}

#[cfg(test)]
mod tests;
