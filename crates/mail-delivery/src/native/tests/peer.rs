//! Test fixture: an owned, short-lived certificate authority and a local TLS
//! peer (`tests/fixtures/zoho_tls_peer.py`) that records what it receives.

#![allow(
    clippy::unwrap_used,
    reason = "fixture setup fails loudly on an unexpected error; that is the intent"
)]

use crate::{MailConfig, Message};
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn config() -> MailConfig {
    MailConfig::new(
        "synthetic_native_send_key_0123456789",
        "sender@example.com",
        "native-fixture-app",
    )
    .unwrap()
}

pub(super) fn message() -> Message {
    Message::new(
        "verification:opaque-native-1",
        "reader@example.com",
        "Sign in",
        "Private code 012345",
        Some("<p>Private code 012345</p>".to_owned()),
    )
    .unwrap()
}

/// A temporary directory that is removed on drop.
pub(super) struct OwnedDirectory(pub(super) PathBuf);

impl Drop for OwnedDirectory {
    fn drop(&mut self) {
        if self.0.exists() {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

/// A running TLS peer; `finish` waits for it and returns its log.
pub(super) struct Peer {
    child: Child,
    log: PathBuf,
}

impl Peer {
    pub(super) fn finish(mut self) -> serde_json::Value {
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

pub(super) fn certificates() -> (OwnedDirectory, PathBuf, PathBuf, PathBuf) {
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
            "/CN=api.zeptomail.com",
            "-keyout",
        ],
        &[&key, Path::new("-out"), &request],
    );
    fs::write(
        &extensions,
        "subjectAltName=DNS:api.zeptomail.com\nbasicConstraints=critical,CA:FALSE\n\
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

pub(super) fn peer(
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
