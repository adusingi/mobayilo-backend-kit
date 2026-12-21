//! Webhook signature verification and the verified event envelope.

use crate::json::{required_id, string};
use crate::{Error, MAX_BODY_BYTES, SIGNATURE_TOLERANCE_SECONDS, SupportedVersion, digest};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

/// Signature-verified, version-checked provider envelope. This is the reusable
/// seam for later protocol parsers, including subscriptions. Its `Debug`
/// does not print the object, which can hold customer data.
#[derive(Clone)]
pub struct VerifiedEnvelope {
    pub(crate) id: String,
    pub(crate) payload_digest: String,
    pub(crate) version: SupportedVersion,
    pub(crate) livemode: bool,
    pub(crate) event_type: String,
    pub(crate) event_created: Option<i64>,
    pub(crate) object: Value,
}

impl VerifiedEnvelope {
    /// The provider event id (`evt_...`). The host must record it and refuse a
    /// second event with the same id: verification does not stop replay.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Lowercase hexadecimal SHA-256 of the raw body that was verified.
    pub fn digest(&self) -> &str {
        &self.payload_digest
    }

    /// The API version the envelope was checked against.
    pub fn version(&self) -> SupportedVersion {
        self.version
    }

    /// True for a live-mode event, false for a test-mode event.
    pub fn livemode(&self) -> bool {
        self.livemode
    }

    /// The event type, for example `checkout.session.completed`.
    pub fn event_type(&self) -> &str {
        &self.event_type
    }

    /// Provider event creation time, when present. Consumers must not use it
    /// as subscription state ordering; it is receipt/audit data only.
    pub fn event_created(&self) -> Option<i64> {
        self.event_created
    }

    /// The event's `data.object`, not yet interpreted.
    pub fn object(&self) -> &Value {
        &self.object
    }
}

impl std::fmt::Debug for VerifiedEnvelope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VerifiedEnvelope")
            .field("id", &self.id)
            .field("event_type", &self.event_type)
            .field("version", &self.version)
            .field("livemode", &self.livemode)
            .finish_non_exhaustive()
    }
}

fn usable_secret(secret: &[u8]) -> bool {
    (16..=256).contains(&secret.len())
}

/// Checks the configured webhook secrets at start-up: 1 to 4 secrets, each
/// 16 to 256 bytes. A failure is a configuration fault
/// ([`Error::InvalidInput`]), not an attack; report it before serving.
pub fn check_secrets(secrets: &[&[u8]]) -> Result<(), Error> {
    if secrets.is_empty()
        || secrets.len() > 4
        || !secrets.iter().all(|secret| usable_secret(secret))
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

/// Verifies the raw body with any currently accepted secret, bounds timestamp
/// skew, and requires the explicitly selected event schema.
///
/// Guarantee: it returns an envelope only if one `v1` signature in the header
/// is the HMAC-SHA256, under one of 1 to 4 secrets (16 to 256 bytes each), of
/// `"{t}."` followed by the exact raw body, and `t` is within
/// [`SIGNATURE_TOLERANCE_SECONDS`] of `now`. Signatures are compared with the
/// constant-time `verify_slice` of `hmac`. A secret outside 16 to 256 bytes
/// is skipped, so one bad secret in a rotation does not stop the others; if
/// no secret is usable the result is [`Error::InvalidInput`] (configuration).
/// Pass the body bytes as received,
/// before any JSON parsing. It does not stop replay inside the tolerance
/// window: the host must deduplicate on [`VerifiedEnvelope::id`].
pub fn verify_envelope(
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    now: i64,
    version: SupportedVersion,
) -> Result<VerifiedEnvelope, Error> {
    if secrets.is_empty()
        || secrets.len() > 4
        || !secrets.iter().any(|secret| usable_secret(secret))
    {
        return Err(Error::InvalidInput);
    }
    if raw.len() > MAX_BODY_BYTES || signature_header.len() > 4096 || now < 0 {
        return Err(Error::Signature);
    }
    let mut timestamp = None;
    let mut signatures = Vec::new();
    for field in signature_header.split(',') {
        let (key, value) = field.trim().split_once('=').ok_or(Error::Signature)?;
        match key {
            "t" => {
                if timestamp.is_some()
                    || value.is_empty()
                    || !value.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(Error::Signature);
                }
                timestamp = Some(value.parse::<i64>().map_err(|_| Error::Signature)?);
            }
            "v1" => {
                if signatures.len() >= 16 || value.len() != 64 {
                    return Err(Error::Signature);
                }
                let mut signature = [0_u8; 32];
                for (index, chunk) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                    let text = std::str::from_utf8(chunk).map_err(|_| Error::Signature)?;
                    signature[index] =
                        u8::from_str_radix(text, 16).map_err(|_| Error::Signature)?;
                }
                signatures.push(signature);
            }
            _ => {}
        }
    }
    let timestamp = timestamp.ok_or(Error::Signature)?;
    if timestamp < 0
        || now.abs_diff(timestamp) > SIGNATURE_TOLERANCE_SECONDS
        || signatures.is_empty()
    {
        return Err(Error::Signature);
    }
    let mut valid = false;
    for secret in secrets.iter().filter(|secret| usable_secret(secret)) {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret).map_err(|_| Error::Signature)?;
        mac.update(format!("{timestamp}.").as_bytes());
        mac.update(raw);
        for signature in &signatures {
            valid |= mac.clone().verify_slice(signature).is_ok();
        }
    }
    if !valid {
        return Err(Error::Signature);
    }

    let envelope: Value = serde_json::from_slice(raw).map_err(|_| Error::Envelope)?;
    if string(&envelope, "object")? != "event"
        || string(&envelope, "api_version")? != version.as_str()
    {
        return Err(Error::Envelope);
    }
    let id = required_id(&envelope, "id")?;
    let livemode = envelope
        .get("livemode")
        .and_then(Value::as_bool)
        .ok_or(Error::Envelope)?;
    let event_type = string(&envelope, "type")?.to_owned();
    let event_created = match envelope.get("created") {
        None => None,
        Some(value) => Some(value.as_i64().ok_or(Error::Envelope)?),
    };
    let object = envelope
        .get("data")
        .and_then(|data| data.get("object"))
        .cloned()
        .ok_or(Error::Envelope)?;
    Ok(VerifiedEnvelope {
        id,
        payload_digest: digest(raw),
        version,
        livemode,
        event_type,
        event_created,
        object,
    })
}
