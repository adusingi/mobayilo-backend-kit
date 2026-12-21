use crate::{
    DeliveryOutcome, InvalidInput, MAX_RESPONSE_BYTES, MailConfig, Message, PreparedRequest,
    UnknownReason, classify_response,
};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use std::fmt;
use std::time::Duration;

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
mod tests {
    use super::*;
    use crate::ProviderRequestId;
    use std::fs;
    use std::io::{BufRead, BufReader};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn config() -> MailConfig {
        MailConfig::new(
            "synthetic_native_send_key_0123456789",
            "sender@example.com",
            "native-fixture-app",
        )
        .unwrap()
    }

    fn message() -> Message {
        Message::new(
            "verification:opaque-native-1",
            "reader@example.com",
            "Sign in",
            "Private code 012345",
            Some("<p>Private code 012345</p>".to_owned()),
        )
        .unwrap()
    }

    struct OwnedDirectory(PathBuf);

    impl Drop for OwnedDirectory {
        fn drop(&mut self) {
            if self.0.exists() {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    struct Peer {
        child: Child,
        log: PathBuf,
    }

    impl Peer {
        fn finish(mut self) -> serde_json::Value {
            let status = self.child.wait().unwrap();
            assert!(status.success(), "owned TLS peer exited {status}");
            serde_json::from_slice(&fs::read(&self.log).unwrap()).unwrap()
        }
    }

    impl Drop for Peer {
        fn drop(&mut self) {
            if self.child.try_wait().ok().flatten().is_none() {
                self.child.kill().unwrap();
                self.child.wait().unwrap();
            }
        }
    }

    fn openssl(arguments: &[&str], paths: &[&Path]) {
        let executable = std::env::var_os("OPENSSL").unwrap_or_else(|| "openssl".into());
        let mut command = Command::new(executable);
        command.args(arguments);
        for path in paths {
            command.arg(path);
        }
        let status = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "owned certificate generation failed");
    }

    fn certificates() -> (OwnedDirectory, PathBuf, PathBuf, PathBuf) {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("mail-delivery-tls-{}-{unique}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let owned = OwnedDirectory(directory.clone());
        let ca = directory.join("ca.pem");
        let ca_key = directory.join("ca-key.pem");
        let request = directory.join("request.pem");
        let certificate = directory.join("server.pem");
        let key = directory.join("server-key.pem");
        let extensions = directory.join("extensions.cnf");
        openssl(
            &[
                "req",
                "-x509",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:P-256",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=mail-delivery synthetic root",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign",
                "-keyout",
            ],
            &[&ca_key, Path::new("-out"), &ca],
        );
        openssl(
            &[
                "req",
                "-new",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:P-256",
                "-nodes",
                "-subj",
                "/CN=cpaas.zoho.com",
                "-keyout",
            ],
            &[&key, Path::new("-out"), &request],
        );
        fs::write(
            &extensions,
            "subjectAltName=DNS:cpaas.zoho.com\nbasicConstraints=critical,CA:FALSE\n\
             keyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\n",
        )
        .unwrap();
        let executable = std::env::var_os("OPENSSL").unwrap_or_else(|| "openssl".into());
        let status = Command::new(executable)
            .args(["x509", "-req", "-in"])
            .arg(&request)
            .arg("-CA")
            .arg(&ca)
            .arg("-CAkey")
            .arg(&ca_key)
            .args(["-CAcreateserial", "-days", "1", "-extfile"])
            .arg(&extensions)
            .arg("-out")
            .arg(&certificate)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(
            status.success(),
            "owned server certificate generation failed"
        );
        (owned, ca, certificate, key)
    }

    fn peer(
        directory: &Path,
        certificate: &Path,
        key: &Path,
        mode: &str,
        delay_ms: u64,
    ) -> (std::net::SocketAddr, Peer) {
        let log = directory.join(format!("{mode}-{delay_ms}.json"));
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zoho_tls_peer.py");
        let mut child = Command::new("python3")
            .arg("-B")
            .arg(script)
            .arg("--cert")
            .arg(certificate)
            .arg("--key")
            .arg(key)
            .arg("--log")
            .arg(&log)
            .arg("--mode")
            .arg(mode)
            .arg("--delay-ms")
            .arg(delay_ms.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line.trim().parse::<u16>().unwrap();
        (
            format!("127.0.0.1:{port}").parse().unwrap(),
            Peer { child, log },
        )
    }

    #[tokio::test]
    async fn owned_https_enforces_request_response_timeout_redirect_and_tls_bounds() {
        let (directory, ca, certificate, key) = certificates();
        let root = reqwest::Certificate::from_pem(&fs::read(ca).unwrap()).unwrap();

        const SHARED_MESSAGE_ID: &str = "verification:opaque-native-shared";
        const FIRST_SEND_KEY: &str = "synthetic_native_first_send_key_0123456789";
        const SECOND_SEND_KEY: &str = "synthetic_native_second_send_key_9876543210";
        const FIRST_SENDER: &str = "first-sender@example.com";
        const SECOND_SENDER: &str = "second-sender@example.com";
        const FIRST_RECIPIENT: &str = "first-reader@example.com";
        const SECOND_RECIPIENT: &str = "second-reader@example.com";
        const FIRST_NAMESPACE: &str = "native-first-app";
        const SECOND_NAMESPACE: &str = "native-second-app";

        let first_config = MailConfig::new(FIRST_SEND_KEY, FIRST_SENDER, FIRST_NAMESPACE).unwrap();
        let second_config =
            MailConfig::new(SECOND_SEND_KEY, SECOND_SENDER, SECOND_NAMESPACE).unwrap();
        let first_message = Message::new(
            SHARED_MESSAGE_ID,
            FIRST_RECIPIENT,
            "Sign in",
            "Private code 012345",
            Some("<p>Private code 012345</p>".to_owned()),
        )
        .unwrap();
        let second_message = Message::new(
            SHARED_MESSAGE_ID,
            SECOND_RECIPIENT,
            "Sign in",
            "Private code 012345",
            Some("<p>Private code 012345</p>".to_owned()),
        )
        .unwrap();
        let first_client_reference = first_config
            .prepare(&first_message)
            .unwrap()
            .client_reference()
            .to_owned();
        let second_client_reference = second_config
            .prepare(&second_message)
            .unwrap()
            .client_reference()
            .to_owned();
        assert_ne!(first_client_reference, second_client_reference);

        let (address, first_success) = peer(&directory.0, &certificate, &key, "success", 0);
        let transport = NativeTransport::for_test_peer(
            first_config,
            address,
            Some(root.clone()),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(
            transport.send(&first_message, Duration::from_secs(2)).await,
            Ok(DeliveryOutcome::Accepted {
                provider_request_id: ProviderRequestId("req-owned-mail-delivery".to_owned())
            })
        );
        let first_observed = first_success.finish();
        assert_eq!(first_observed["tls"], true);
        assert_eq!(first_observed["requests"], 1);
        assert_eq!(first_observed["method"], "POST");
        assert_eq!(first_observed["target"], "/v1.1/email");
        assert_eq!(
            first_observed["authorization"],
            format!("Zoho-enczapikey {FIRST_SEND_KEY}")
        );
        assert_ne!(
            first_observed["authorization"],
            format!("Zoho-enczapikey {SECOND_SEND_KEY}")
        );
        assert_eq!(first_observed["body"]["from"]["address"], FIRST_SENDER);
        assert_ne!(first_observed["body"]["from"]["address"], SECOND_SENDER);
        assert_eq!(
            first_observed["body"]["to"][0]["email_address"]["address"],
            FIRST_RECIPIENT
        );
        assert_ne!(
            first_observed["body"]["to"][0]["email_address"]["address"],
            SECOND_RECIPIENT
        );
        assert_eq!(
            first_observed["body"]["client_reference"],
            first_client_reference
        );
        assert_ne!(
            first_observed["body"]["client_reference"],
            second_client_reference
        );
        assert_eq!(first_observed["body"]["track_opens"], false);
        assert_eq!(first_observed["body"]["track_clicks"], false);

        let (address, second_success) = peer(&directory.0, &certificate, &key, "success", 0);
        let transport = NativeTransport::for_test_peer(
            second_config,
            address,
            Some(root.clone()),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(
            transport
                .send(&second_message, Duration::from_secs(2))
                .await,
            Ok(DeliveryOutcome::Accepted {
                provider_request_id: ProviderRequestId("req-owned-mail-delivery".to_owned())
            })
        );
        let second_observed = second_success.finish();
        assert_eq!(second_observed["tls"], true);
        assert_eq!(second_observed["requests"], 1);
        assert_eq!(second_observed["method"], "POST");
        assert_eq!(second_observed["target"], "/v1.1/email");
        assert_eq!(
            second_observed["authorization"],
            format!("Zoho-enczapikey {SECOND_SEND_KEY}")
        );
        assert_ne!(
            second_observed["authorization"],
            format!("Zoho-enczapikey {FIRST_SEND_KEY}")
        );
        assert_eq!(second_observed["body"]["from"]["address"], SECOND_SENDER);
        assert_ne!(second_observed["body"]["from"]["address"], FIRST_SENDER);
        assert_eq!(
            second_observed["body"]["to"][0]["email_address"]["address"],
            SECOND_RECIPIENT
        );
        assert_ne!(
            second_observed["body"]["to"][0]["email_address"]["address"],
            FIRST_RECIPIENT
        );
        assert_eq!(
            second_observed["body"]["client_reference"],
            second_client_reference
        );
        assert_ne!(
            second_observed["body"]["client_reference"],
            first_client_reference
        );
        assert_eq!(second_observed["body"]["track_opens"], false);
        assert_eq!(second_observed["body"]["track_clicks"], false);

        let (address, malformed) = peer(&directory.0, &certificate, &key, "malformed", 0);
        let transport = NativeTransport::for_test_peer(
            config(),
            address,
            Some(root.clone()),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(
            transport.send(&message(), Duration::from_secs(2)).await,
            Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::MalformedSuccess
            })
        );
        assert_eq!(malformed.finish()["requests"], 1);

        let (address, oversized) = peer(&directory.0, &certificate, &key, "oversized", 0);
        let transport = NativeTransport::for_test_peer(
            config(),
            address,
            Some(root.clone()),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(
            transport.send(&message(), Duration::from_secs(2)).await,
            Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::ResponseTooLarge
            })
        );
        assert_eq!(oversized.finish()["requests"], 1);

        let (address, rejected) = peer(&directory.0, &certificate, &key, "rejected", 0);
        let transport = NativeTransport::for_test_peer(
            config(),
            address,
            Some(root.clone()),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(
            transport.send(&message(), Duration::from_secs(2)).await,
            Ok(DeliveryOutcome::Rejected { status: 400 })
        );
        assert_eq!(rejected.finish()["requests"], 1);

        let (address, redirect) = peer(&directory.0, &certificate, &key, "redirect", 0);
        let transport = NativeTransport::for_test_peer(
            config(),
            address,
            Some(root.clone()),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(
            transport.send(&message(), Duration::from_secs(2)).await,
            Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::UnexpectedStatus
            })
        );
        assert_eq!(redirect.finish()["requests"], 1);

        let (address, slow) = peer(&directory.0, &certificate, &key, "success", 250);
        let transport = NativeTransport::for_test_peer(
            config(),
            address,
            Some(root.clone()),
            Duration::from_millis(100),
        )
        .unwrap();
        assert_eq!(
            transport.send(&message(), Duration::from_millis(100)).await,
            Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::Timeout
            })
        );
        assert_eq!(slow.finish()["requests"], 1);

        let (address, untrusted) = peer(&directory.0, &certificate, &key, "success", 0);
        let transport =
            NativeTransport::for_test_peer(config(), address, None, Duration::from_secs(2))
                .unwrap();
        assert_eq!(
            transport.send(&message(), Duration::from_secs(2)).await,
            Ok(DeliveryOutcome::Unknown {
                reason: UnknownReason::Network
            })
        );
        assert_eq!(untrusted.finish()["requests"], 0);

        let transport = NativeTransport::new(config()).unwrap();
        assert_eq!(
            transport.send(&message(), Duration::ZERO).await,
            Err(InvalidInput::Expired)
        );
    }
}
