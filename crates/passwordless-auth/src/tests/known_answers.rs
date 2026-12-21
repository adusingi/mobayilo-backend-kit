//! Known-answer tests that freeze the digest outputs.

use super::*;

/// Known-answer test: the digests for fixed inputs, computed independently
/// (HKDF-SHA256 and HMAC-SHA256 from the Python standard library). The salt
/// is frozen from the first release tag; this test fails if it changes.
#[test]
fn digests_match_the_known_answers() {
    let key = keys(7);
    let id = "12345678-1234-4234-8234-123456789abc";
    let hex = |digest: ProofDigest| {
        digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    let code = proof_digest(&key.code, "app-a", "sign-in", "user-1", id, b"012345");
    let link_secret = "ab".repeat(32);
    let link = proof_digest(
        &key.link,
        "app-a",
        "sign-in",
        "user-1",
        id,
        link_secret.as_bytes(),
    );
    assert_eq!(
        hex(code),
        "2f4369516de5a930c59ecf2ab1a6b8589bfbcc4a9b25159c3a33050bdeac88c1"
    );
    assert_eq!(
        hex(link),
        "3824a058be900c548d3e4cd735d5ae62a43c2b89006921cc6741bfc3ff9dcc71"
    );
}
