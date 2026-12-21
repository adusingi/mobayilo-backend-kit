//! Async SQLx/SQLite reference for atomic passwordless redemption.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. Every successful redemption uses an owned
//! `BEGIN IMMEDIATE` transaction to consume one challenge, recheck the current
//! browser session and authorization, retire that session, and insert exactly
//! one replacement session with a unique authentication cause. Bearer material
//! is returned only after an acknowledged commit.

use passwordless_auth::{ChallengeKeys, ChallengeRecord, Proof, Refusal, Transition, evaluate};
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};
use std::time::{SystemTime, UNIX_EPOCH};

/// Schema used by the reference. Applications must own and review their schema.
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS passwordless_challenges (
    app TEXT NOT NULL,
    purpose TEXT NOT NULL,
    identifier TEXT NOT NULL,
    principal TEXT NOT NULL,
    revision INTEGER NOT NULL,
    code_digest BLOB NOT NULL CHECK(length(code_digest) = 32),
    link_digest BLOB NOT NULL CHECK(length(link_digest) = 32),
    expires_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL,
    attempt_limit INTEGER NOT NULL,
    consumed_at INTEGER,
    PRIMARY KEY(app, purpose, identifier)
);
CREATE TABLE IF NOT EXISTS browser_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    token_digest BLOB NOT NULL UNIQUE CHECK(length(token_digest) = 32),
    csrf_state BLOB NOT NULL CHECK(length(csrf_state) = 32),
    authorized INTEGER NOT NULL CHECK(authorized IN (0, 1)),
    expires_at INTEGER NOT NULL,
    retired_at INTEGER
);
CREATE TABLE IF NOT EXISTS authentication_causes (
    app TEXT NOT NULL,
    challenge_id TEXT NOT NULL,
    session_id INTEGER NOT NULL UNIQUE REFERENCES browser_sessions(id),
    PRIMARY KEY(app, challenge_id)
);
"#;

/// A database failure whose raw engine text is intentionally not exposed by
/// this reusable boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    Unavailable,
    InvalidRecord,
    Random,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "passwordless storage is unavailable",
            Self::InvalidRecord => "passwordless durable record is invalid",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for StorageError {}

/// A current or newly issued browser bearer. It deliberately has no `Debug`,
/// `Display`, `Clone`, or serialization implementation.
pub struct SessionBearer {
    token: String,
    csrf: String,
}

impl SessionBearer {
    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The bounded result of the authoritative database operation.
pub enum RedeemOutcome {
    /// A wrong proof durably consumed one attempt.
    InvalidProof { attempts: u32 },
    /// The proof was refused without a mutation.
    Refused(Refusal),
    /// Current browser authorization did not permit session rotation.
    AuthorizationDenied,
    /// Another durable operation changed the expected row.
    Contended,
    /// The commit result was not acknowledged. No bearer is available and the
    /// caller must restart login; rollback or safe retry is not promised.
    CommitUnknown,
    /// Storage failed before an acknowledged commit.
    Unavailable,
    /// One fresh bearer became usable after commit.
    Authenticated(SessionBearer),
}

/// Inputs to one exact app/purpose/challenge redemption.
pub struct RedeemRequest<'a> {
    pub app: &'a str,
    pub purpose: &'a str,
    pub challenge_id: &'a str,
    pub proof: Proof<'a>,
    pub current_session_token: &'a str,
    /// Host-selected expiry for the replacement session. It is still bounded by
    /// the current session expiry in this reference.
    pub requested_session_expires_at: i64,
}

/// Creates the concrete reference schema.
pub async fn initialize(pool: &SqlitePool) -> Result<(), StorageError> {
    sqlx::raw_sql(SCHEMA)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| StorageError::Unavailable)
}

/// Inserts an issued pure challenge record into the durable reference table.
pub async fn insert_challenge(
    pool: &SqlitePool,
    record: &ChallengeRecord,
) -> Result<(), StorageError> {
    sqlx::query(
        r#"INSERT INTO passwordless_challenges
           (app, purpose, identifier, principal, revision, code_digest, link_digest,
            expires_at, attempts, attempt_limit, consumed_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(record.app())
    .bind(record.purpose())
    .bind(record.identifier())
    .bind(record.principal())
    .bind(i64::try_from(record.revision()).map_err(|_| StorageError::InvalidRecord)?)
    .bind(&record.code_digest()[..])
    .bind(&record.link_digest()[..])
    .bind(record.expires_at())
    .bind(i64::from(record.attempts()))
    .bind(i64::from(record.attempt_limit()))
    .bind(record.consumed_at())
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(|_| StorageError::Unavailable)
}

/// Creates a host-owned current browser session for a local demonstration.
pub async fn create_browser_session(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
    authorized: bool,
    expires_at: i64,
) -> Result<SessionBearer, StorageError> {
    let bearer = new_bearer()?;
    sqlx::query(
        r#"INSERT INTO browser_sessions
           (app, principal, token_digest, csrf_state, authorized, expires_at)
           VALUES (?, ?, ?, ?, ?, ?)"#,
    )
    .bind(app)
    .bind(principal)
    .bind(session_digest(bearer.token.as_bytes()).to_vec())
    .bind(
        decode_hex(&bearer.csrf)
            .ok_or(StorageError::Random)?
            .to_vec(),
    )
    .bind(if authorized { 1_i64 } else { 0_i64 })
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(|_| StorageError::Unavailable)?;
    Ok(bearer)
}

/// Authoritatively consumes a proof and rotates a currently authorized session.
pub async fn redeem_and_rotate(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
) -> RedeemOutcome {
    redeem_inner(pool, keys, request, TestHook::None).await
}

#[derive(Default)]
enum TestHook {
    #[default]
    None,
    #[cfg(test)]
    FailAfterConsumption,
    #[cfg(test)]
    FailAfterSessionInsert,
    #[cfg(test)]
    PauseBeforeCommit {
        reached: tokio::sync::oneshot::Sender<()>,
        release: std::sync::Arc<tokio::sync::Notify>,
    },
}

async fn redeem_inner(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
    hook: TestHook,
) -> RedeemOutcome {
    // Pool::begin_with owns its acquired connection for the Transaction's life.
    let mut tx = match pool.begin_with("BEGIN IMMEDIATE").await {
        Ok(tx) => tx,
        Err(_) => return RedeemOutcome::Unavailable,
    };
    let fresh_now = now_unix_seconds();
    let record =
        match load_challenge(&mut tx, request.app, request.purpose, request.challenge_id).await {
            Ok(Some(record)) => record,
            Ok(None) => return RedeemOutcome::Refused(Refusal::ScopeMismatch),
            Err(_) => return RedeemOutcome::Unavailable,
        };
    match evaluate(
        keys,
        &record,
        request.app,
        request.purpose,
        request.challenge_id,
        request.proof,
        fresh_now,
    ) {
        Transition::Refused(reason) => RedeemOutcome::Refused(reason),
        Transition::Invalid {
            expected_revision,
            next_revision,
            next_attempts,
        } => {
            let updated = sqlx::query(
                r#"UPDATE passwordless_challenges
                   SET attempts = ?, revision = ?
                   WHERE app = ? AND purpose = ? AND identifier = ?
                     AND revision = ? AND consumed_at IS NULL
                     AND expires_at > ? AND attempts < attempt_limit"#,
            )
            .bind(i64::from(next_attempts))
            .bind(as_i64(next_revision))
            .bind(request.app)
            .bind(request.purpose)
            .bind(request.challenge_id)
            .bind(as_i64(expected_revision))
            .bind(fresh_now)
            .execute(&mut *tx)
            .await;
            if !matches!(updated, Ok(result) if result.rows_affected() == 1) {
                return RedeemOutcome::Contended;
            }
            if record.expires_at() <= now_unix_seconds() {
                return RedeemOutcome::Refused(Refusal::Expired);
            }
            match tx.commit().await {
                Ok(()) => RedeemOutcome::InvalidProof {
                    attempts: next_attempts,
                },
                Err(_) => RedeemOutcome::CommitUnknown,
            }
        }
        Transition::Proven(proposal) => {
            let current_digest = session_digest(request.current_session_token.as_bytes());
            let current = sqlx::query(
                r#"SELECT id, principal, expires_at FROM browser_sessions
                   WHERE app = ? AND token_digest = ? AND authorized = 1
                     AND retired_at IS NULL AND expires_at > ?"#,
            )
            .bind(request.app)
            .bind(current_digest.as_slice())
            .bind(fresh_now)
            .fetch_optional(&mut *tx)
            .await;
            let current = match current {
                Ok(Some(row)) => row,
                Ok(None) => return RedeemOutcome::AuthorizationDenied,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let session_id: i64 = match current.try_get("id") {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let session_principal: String = match current.try_get("principal") {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let current_expires_at: i64 = match current.try_get("expires_at") {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            if session_principal != record.principal() {
                return RedeemOutcome::AuthorizationDenied;
            }
            let consumed = sqlx::query(
                r#"UPDATE passwordless_challenges
                   SET consumed_at = ?, revision = ?
                   WHERE app = ? AND purpose = ? AND identifier = ?
                     AND revision = ? AND consumed_at IS NULL
                     AND expires_at > ? AND attempts < attempt_limit"#,
            )
            .bind(proposal.consumed_at())
            .bind(as_i64(proposal.next_revision()))
            .bind(request.app)
            .bind(request.purpose)
            .bind(request.challenge_id)
            .bind(as_i64(proposal.expected_revision()))
            .bind(fresh_now)
            .execute(&mut *tx)
            .await;
            if !matches!(consumed, Ok(result) if result.rows_affected() == 1) {
                return RedeemOutcome::Contended;
            }
            #[cfg(test)]
            if matches!(&hook, TestHook::FailAfterConsumption) {
                return RedeemOutcome::Unavailable;
            }
            let retired = sqlx::query(
                r#"UPDATE browser_sessions SET retired_at = ?
                   WHERE id = ? AND app = ? AND authorized = 1
                     AND retired_at IS NULL AND expires_at > ?"#,
            )
            .bind(fresh_now)
            .bind(session_id)
            .bind(request.app)
            .bind(fresh_now)
            .execute(&mut *tx)
            .await;
            if !matches!(retired, Ok(result) if result.rows_affected() == 1) {
                return RedeemOutcome::AuthorizationDenied;
            }
            let bearer = match new_bearer() {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let replacement_expiry = request.requested_session_expires_at.min(current_expires_at);
            let inserted = sqlx::query(
                r#"INSERT INTO browser_sessions
                   (app, principal, token_digest, csrf_state, authorized, expires_at)
                   VALUES (?, ?, ?, ?, 1, ?)"#,
            )
            .bind(request.app)
            .bind(record.principal())
            .bind(session_digest(bearer.token.as_bytes()).to_vec())
            .bind(match decode_hex(&bearer.csrf) {
                Some(bytes) => bytes.to_vec(),
                None => return RedeemOutcome::Unavailable,
            })
            .bind(replacement_expiry)
            .execute(&mut *tx)
            .await;
            let replacement_id = match inserted {
                Ok(result) => result.last_insert_rowid(),
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let cause = sqlx::query(
                r#"INSERT INTO authentication_causes(app, challenge_id, session_id)
                   VALUES (?, ?, ?)"#,
            )
            .bind(request.app)
            .bind(request.challenge_id)
            .bind(replacement_id)
            .execute(&mut *tx)
            .await;
            if cause.is_err() {
                return RedeemOutcome::Contended;
            }
            #[cfg(test)]
            if matches!(&hook, TestHook::FailAfterSessionInsert) {
                return RedeemOutcome::Unavailable;
            }
            // This fresh read occurs after every write and possible lock wait.
            let final_now = now_unix_seconds();
            if record.expires_at() <= final_now
                || current_expires_at <= final_now
                || replacement_expiry <= final_now
            {
                return RedeemOutcome::Refused(Refusal::Expired);
            }
            #[cfg(test)]
            if let TestHook::PauseBeforeCommit { reached, release } = hook {
                let _ = reached.send(());
                release.notified().await;
            }
            match tx.commit().await {
                Ok(()) => RedeemOutcome::Authenticated(bearer),
                Err(_) => RedeemOutcome::CommitUnknown,
            }
        }
    }
}

async fn load_challenge(
    tx: &mut Transaction<'_, Sqlite>,
    app: &str,
    purpose: &str,
    identifier: &str,
) -> Result<Option<ChallengeRecord>, StorageError> {
    let row = sqlx::query(
        r#"SELECT app, principal, purpose, identifier, revision, code_digest,
                  link_digest, expires_at, attempts, attempt_limit, consumed_at
           FROM passwordless_challenges
           WHERE app = ? AND purpose = ? AND identifier = ?"#,
    )
    .bind(app)
    .bind(purpose)
    .bind(identifier)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| StorageError::Unavailable)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let code: Vec<u8> = row
        .try_get("code_digest")
        .map_err(|_| StorageError::InvalidRecord)?;
    let link: Vec<u8> = row
        .try_get("link_digest")
        .map_err(|_| StorageError::InvalidRecord)?;
    let revision: i64 = row
        .try_get("revision")
        .map_err(|_| StorageError::InvalidRecord)?;
    let attempts: i64 = row
        .try_get("attempts")
        .map_err(|_| StorageError::InvalidRecord)?;
    let attempt_limit: i64 = row
        .try_get("attempt_limit")
        .map_err(|_| StorageError::InvalidRecord)?;
    ChallengeRecord::restore(
        row.try_get("app")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("principal")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("purpose")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("identifier")
            .map_err(|_| StorageError::InvalidRecord)?,
        u64::try_from(revision).map_err(|_| StorageError::InvalidRecord)?,
        code.try_into().map_err(|_| StorageError::InvalidRecord)?,
        link.try_into().map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("expires_at")
            .map_err(|_| StorageError::InvalidRecord)?,
        u32::try_from(attempts).map_err(|_| StorageError::InvalidRecord)?,
        u32::try_from(attempt_limit).map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("consumed_at")
            .map_err(|_| StorageError::InvalidRecord)?,
    )
    .map(Some)
    .map_err(|_| StorageError::InvalidRecord)
}

fn new_bearer() -> Result<SessionBearer, StorageError> {
    Ok(SessionBearer {
        token: random_hex()?,
        csrf: random_hex()?,
    })
}

fn random_hex() -> Result<String, StorageError> {
    let mut bytes = [0_u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| StorageError::Random)?;
    Ok(hex(&bytes))
}

fn session_digest(token: &[u8]) -> [u8; 32] {
    let mut value = [0_u8; 32];
    value.copy_from_slice(digest(&SHA256, token).as_ref());
    value
}

fn now_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|value| i64::try_from(value.as_secs()).ok())
        .unwrap_or(i64::MAX)
}

fn as_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

fn decode_hex(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 {
        return None;
    }
    let mut result = [0_u8; 32];
    for (output, pair) in result.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *output = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(result)
}

fn nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use passwordless_auth::{ChallengePolicy, issue};
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::path::{Path, PathBuf};
    use std::str::FromStr;
    use std::sync::Arc;
    use std::time::Duration;

    struct OwnedDirectory(PathBuf);

    impl Drop for OwnedDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct Fixture {
        path: PathBuf,
        first: SqlitePool,
        second: SqlitePool,
        _directory: OwnedDirectory,
    }

    impl Fixture {
        async fn new(name: &str) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "shared-auth-sqlite-{name}-{}",
                random_hex().unwrap()
            ));
            std::fs::create_dir(&directory).unwrap();
            let directory = OwnedDirectory(directory);
            let path = directory.0.join("auth.sqlite3");
            let first = connect(&path).await;
            initialize(&first).await.unwrap();
            let second = connect(&path).await;
            Self {
                path,
                first,
                second,
                _directory: directory,
            }
        }

        async fn reopen(&self) -> SqlitePool {
            connect(&self.path).await
        }
    }

    async fn connect(path: &Path) -> SqlitePool {
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
            .unwrap()
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap()
    }

    fn keys() -> ChallengeKeys {
        ChallengeKeys::new(&[42; 32]).unwrap()
    }

    async fn prepared(
        fixture: &Fixture,
        lifetime: Duration,
    ) -> (
        ChallengeRecord,
        passwordless_auth::DeliverySecrets,
        SessionBearer,
    ) {
        let now = now_unix_seconds();
        let (record, secrets) = issue(
            &keys(),
            ChallengePolicy::new(lifetime, 12).unwrap(),
            "app-a",
            "principal-a",
            "sign-in",
            now,
        )
        .unwrap();
        insert_challenge(&fixture.first, &record).await.unwrap();
        let session =
            create_browser_session(&fixture.first, "app-a", "principal-a", true, now + 600)
                .await
                .unwrap();
        (record, secrets, session)
    }

    fn request<'a>(
        record: &'a ChallengeRecord,
        proof: Proof<'a>,
        session: &'a SessionBearer,
    ) -> RedeemRequest<'a> {
        RedeemRequest {
            app: "app-a",
            purpose: "sign-in",
            challenge_id: record.identifier(),
            proof,
            current_session_token: session.token(),
            requested_session_expires_at: now_unix_seconds() + 600,
        }
    }

    async fn counts(pool: &SqlitePool, record: &ChallengeRecord) -> (i64, i64, i64) {
        let consumed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM passwordless_challenges WHERE identifier = ? AND consumed_at IS NOT NULL",
        )
        .bind(record.identifier())
        .fetch_one(pool)
        .await
        .unwrap();
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM browser_sessions WHERE app = 'app-a' AND retired_at IS NULL",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        let causes: i64 = sqlx::query_scalar("SELECT count(*) FROM authentication_causes")
            .fetch_one(pool)
            .await
            .unwrap();
        (consumed, active, causes)
    }

    #[tokio::test]
    async fn independent_connections_code_code_race_creates_one_session() {
        let fixture = Fixture::new("code-code").await;
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
        let key = keys();
        let first = redeem_and_rotate(
            &fixture.first,
            &key,
            request(&record, Proof::Code(secrets.code()), &session),
        );
        let second = redeem_and_rotate(
            &fixture.second,
            &key,
            request(&record, Proof::Code(secrets.code()), &session),
        );
        let (first, second) = tokio::join!(first, second);
        assert_eq!(
            usize::from(matches!(first, RedeemOutcome::Authenticated(_)))
                + usize::from(matches!(second, RedeemOutcome::Authenticated(_))),
            1
        );
        assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
    }

    #[tokio::test]
    async fn independent_connections_code_link_race_creates_one_session() {
        let fixture = Fixture::new("code-link").await;
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
        let key = keys();
        let first = redeem_and_rotate(
            &fixture.first,
            &key,
            request(&record, Proof::Code(secrets.code()), &session),
        );
        let second = redeem_and_rotate(
            &fixture.second,
            &key,
            request(&record, Proof::Link(secrets.link_token()), &session),
        );
        let (first, second) = tokio::join!(first, second);
        assert_eq!(
            usize::from(matches!(first, RedeemOutcome::Authenticated(_)))
                + usize::from(matches!(second, RedeemOutcome::Authenticated(_))),
            1
        );
        assert_eq!(counts(&fixture.first, &record).await, (1, 1, 1));
    }

    #[tokio::test]
    async fn concurrent_wrong_attempts_are_both_durable() {
        let fixture = Fixture::new("wrong-attempts").await;
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
        let wrong_first = if secrets.code() == "000000" {
            "000001"
        } else {
            "000000"
        };
        let wrong_second = if secrets.code() == "111111" {
            "111112"
        } else {
            "111111"
        };
        let key = keys();
        let first = redeem_and_rotate(
            &fixture.first,
            &key,
            request(&record, Proof::Code(wrong_first), &session),
        );
        let second = redeem_and_rotate(
            &fixture.second,
            &key,
            request(&record, Proof::Code(wrong_second), &session),
        );
        let _ = tokio::join!(first, second);
        let attempts: i64 =
            sqlx::query_scalar("SELECT attempts FROM passwordless_challenges WHERE identifier = ?")
                .bind(record.identifier())
                .fetch_one(&fixture.first)
                .await
                .unwrap();
        assert_eq!(attempts, 2);
    }

    #[tokio::test]
    async fn failures_after_consumption_or_session_insert_roll_back_everything() {
        for hook in [
            TestHook::FailAfterConsumption,
            TestHook::FailAfterSessionInsert,
        ] {
            let fixture = Fixture::new("rollback").await;
            let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
            let result = redeem_inner(
                &fixture.first,
                &keys(),
                request(&record, Proof::Code(secrets.code()), &session),
                hook,
            )
            .await;
            assert!(matches!(result, RedeemOutcome::Unavailable));
            assert_eq!(counts(&fixture.first, &record).await, (0, 1, 0));
        }
    }

    #[tokio::test]
    async fn authorization_and_unique_cause_failures_roll_back_success_mutations() {
        let unauthorized = Fixture::new("authorization-rollback").await;
        let (record, secrets, session) = prepared(&unauthorized, Duration::from_secs(60)).await;
        sqlx::query("UPDATE browser_sessions SET authorized = 0")
            .execute(&unauthorized.first)
            .await
            .unwrap();
        let denied = redeem_and_rotate(
            &unauthorized.first,
            &keys(),
            request(&record, Proof::Code(secrets.code()), &session),
        )
        .await;
        assert!(matches!(denied, RedeemOutcome::AuthorizationDenied));
        assert_eq!(counts(&unauthorized.first, &record).await, (0, 1, 0));

        let insertion = Fixture::new("insertion-rollback").await;
        let (record, secrets, session) = prepared(&insertion, Duration::from_secs(60)).await;
        let old_session_id: i64 =
            sqlx::query_scalar("SELECT id FROM browser_sessions WHERE retired_at IS NULL")
                .fetch_one(&insertion.first)
                .await
                .unwrap();
        sqlx::query(
            "INSERT INTO authentication_causes(app, challenge_id, session_id) VALUES (?, ?, ?)",
        )
        .bind("app-a")
        .bind(record.identifier())
        .bind(old_session_id)
        .execute(&insertion.first)
        .await
        .unwrap();
        let refused = redeem_and_rotate(
            &insertion.first,
            &keys(),
            request(&record, Proof::Link(secrets.link_token()), &session),
        )
        .await;
        assert!(matches!(refused, RedeemOutcome::Contended));
        let consumed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM passwordless_challenges WHERE identifier = ? AND consumed_at IS NOT NULL",
        )
        .bind(record.identifier())
        .fetch_one(&insertion.first)
        .await
        .unwrap();
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM browser_sessions WHERE app = 'app-a' AND retired_at IS NULL",
        )
        .fetch_one(&insertion.first)
        .await
        .unwrap();
        assert_eq!((consumed, active), (0, 1));
    }

    #[tokio::test]
    async fn expiry_during_begin_immediate_lock_wait_refuses() {
        let fixture = Fixture::new("lock-expiry").await;
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(1)).await;
        let blocker = fixture.first.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let key = keys();
        let redeem = redeem_and_rotate(
            &fixture.second,
            &key,
            request(&record, Proof::Code(secrets.code()), &session),
        );
        tokio::pin!(redeem);
        tokio::select! {
            _ = &mut redeem => panic!("redemption did not wait for the write lock"),
            _ = tokio::time::sleep(Duration::from_millis(1200)) => {}
        }
        blocker.commit().await.unwrap();
        assert!(matches!(
            redeem.await,
            RedeemOutcome::Refused(Refusal::Expired)
        ));
        assert_eq!(counts(&fixture.first, &record).await, (0, 1, 0));
    }

    #[tokio::test]
    async fn cancellation_before_commit_returns_no_bearer_and_this_run_rolls_back() {
        let fixture = Fixture::new("cancel").await;
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
        let (reached_tx, reached_rx) = tokio::sync::oneshot::channel();
        let release = Arc::new(tokio::sync::Notify::new());
        let task = tokio::spawn({
            let pool = fixture.first.clone();
            let record_id = record.identifier().to_owned();
            let code = secrets.code().to_owned();
            let token = session.token().to_owned();
            let release = Arc::clone(&release);
            async move {
                redeem_inner(
                    &pool,
                    &keys(),
                    RedeemRequest {
                        app: "app-a",
                        purpose: "sign-in",
                        challenge_id: &record_id,
                        proof: Proof::Code(&code),
                        current_session_token: &token,
                        requested_session_expires_at: now_unix_seconds() + 600,
                    },
                    TestHook::PauseBeforeCommit {
                        reached: reached_tx,
                        release,
                    },
                )
                .await
            }
        });
        reached_rx.await.unwrap();
        task.abort();
        let _ = task.await;
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if counts(&fixture.second, &record).await == (0, 1, 0) {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn restart_preserves_replay_rejection() {
        let fixture = Fixture::new("restart").await;
        let (record, secrets, session) = prepared(&fixture, Duration::from_secs(60)).await;
        let first = redeem_and_rotate(
            &fixture.first,
            &keys(),
            request(&record, Proof::Link(secrets.link_token()), &session),
        )
        .await;
        assert!(matches!(first, RedeemOutcome::Authenticated(_)));
        fixture.first.close().await;
        fixture.second.close().await;
        let reopened = fixture.reopen().await;
        let replay = redeem_and_rotate(
            &reopened,
            &keys(),
            request(&record, Proof::Link(secrets.link_token()), &session),
        )
        .await;
        assert!(matches!(replay, RedeemOutcome::Refused(Refusal::Consumed)));
        reopened.close().await;
    }
}
