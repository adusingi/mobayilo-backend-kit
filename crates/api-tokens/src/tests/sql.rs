//! Every statement binds exactly its parameters, and the builders refuse
//! bad input before any statement exists.

use super::*;
use crate::sql::{self, CreateMode, FoundRow, Statement, TouchInterval, Value};
use crate::{Error, Permissions, TokenDigest};
use std::sync::LazyLock;
use std::time::Duration;

const NOW: i64 = 1_766_000_000;
static NONE: LazyLock<Permissions> = LazyLock::new(Permissions::default);
const HEX: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// The highest `?N` in the SQL text; every `?` is numbered.
fn highest_parameter(sql: &str) -> usize {
    let mut highest = 0;
    for (index, _) in sql.match_indices('?') {
        let digits: String = sql[index + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        assert!(!digits.is_empty(), "every parameter is numbered: {sql}");
        highest = highest.max(digits.parse().unwrap());
    }
    highest
}

fn assert_binds(statement: &Statement<'_>) {
    let sql = statement.sql();
    let highest = highest_parameter(sql);
    assert_eq!(statement.params().len(), highest, "{sql}");
    for number in 1..=highest {
        let used = [" ", ")", ","]
            .iter()
            .any(|end| sql.contains(&format!("?{number}{end}")))
            || sql.ends_with(&format!("?{number}"));
        assert!(used, "?{number} is unused in {sql}");
    }
}

fn found(id: i64, digest: Vec<u8>, last_used_at: Option<i64>) -> FoundRow {
    FoundRow {
        id,
        principal: "user-1".to_owned(),
        name: "CI".to_owned(),
        digest,
        last_used_at,
        permissions: String::new(),
    }
}

#[test]
fn every_builder_binds_every_numbered_parameter() {
    let new = format().generate().unwrap();
    let digest = TokenDigest::from_hex(HEX).unwrap();
    let hint = format().hint(PREFIX).unwrap();
    let presented = presented(&token());
    let find = sql::find_active("app-a", &presented).unwrap();
    let active = find
        .accepted(found(7, presented.digest.to_vec(), None))
        .unwrap();
    let mut statements = sql::create(
        "app-a",
        "user-1",
        &new,
        "CI",
        &NONE,
        CreateMode::AtMost(3),
        NOW,
    )
    .unwrap()
    .statements;
    for newest_seen in [None, Some(7)] {
        let mode = CreateMode::Replace { newest_seen };
        statements.extend(
            sql::create("app-a", "user-1", &new, "CI", &NONE, mode, NOW)
                .unwrap()
                .statements,
        );
    }
    statements.push(sql::import("app-a", "user-1", &digest, &hint, "old", NOW).unwrap());
    statements.push(find.statement());
    statements.push(
        sql::touch("app-a", &active, TouchInterval::default(), NOW)
            .unwrap()
            .unwrap(),
    );
    statements.push(sql::list("app-a", "user-1").unwrap());
    statements.push(sql::set_permissions("app-a", "user-1", 7, &NONE).unwrap());
    statements.push(sql::revoke("app-a", "user-1", 7, NOW).unwrap());
    statements.push(sql::revoke_all("app-a", "user-1", NOW).unwrap());
    assert_eq!(statements.len(), 12);
    for statement in &statements {
        assert_binds(statement);
    }
}

#[test]
fn replace_is_one_batch_that_inserts_when_the_newest_is_the_seen_one_then_revokes() {
    let new = format().generate().unwrap();
    let replace = |newest_seen| {
        let mode = CreateMode::Replace { newest_seen };
        sql::create("app-a", "user-1", &new, "CI", &NONE, mode, NOW)
            .unwrap()
            .statements
    };
    let batch = replace(Some(7));
    let order: Vec<_> = batch.iter().map(Statement::sql).collect();
    assert_eq!(
        order,
        [sql::INSERT_REPLACING_TOKEN, sql::REVOKE_REPLACED_TOKENS]
    );
    assert!(matches!(batch[0].params()[7], Value::Integer(7)));
    // No active token seen: 0, which no row id is.
    assert!(matches!(replace(None)[0].params()[7], Value::Integer(0)));
    assert!(matches!(batch[1].params()[3], Value::Blob(digest) if digest == new.digest));
    let single = sql::create(
        "app-a",
        "user-1",
        &new,
        "CI",
        &NONE,
        CreateMode::AtMost(1),
        NOW,
    )
    .unwrap();
    assert_eq!(single.statements().len(), 1);
}

#[test]
fn the_replace_guards_are_inside_the_statements() {
    assert!(sql::INSERT_REPLACING_TOKEN.contains(
        "WHERE (SELECT coalesce(max(id), 0) FROM api_tokens \
         WHERE app = ?1 AND principal = ?2 AND revoked_at IS NULL) = ?8"
    ));
    assert!(sql::REVOKE_REPLACED_TOKENS.contains(
        "AND id < (SELECT id FROM api_tokens WHERE digest = ?4 \
         AND app = ?1 AND principal = ?2 AND revoked_at IS NULL)"
    ));
    let new = format().generate().unwrap();
    for bad in [0, -1, 1 << 53] {
        let mode = CreateMode::Replace {
            newest_seen: Some(bad),
        };
        let refused = sql::create("app-a", "user-1", &new, "CI", &NONE, mode, NOW);
        assert!(matches!(refused, Err(Error::InvalidInput)), "{bad}");
    }
}

#[test]
fn the_limit_is_checked_inside_the_insert() {
    assert!(sql::CREATE_TOKEN.contains(
        "WHERE (SELECT count(*) FROM api_tokens WHERE app = ?1 AND principal = ?2 \
         AND revoked_at IS NULL) < ?8"
    ));
    assert!(sql::IMPORT_TOKEN.contains("ON CONFLICT(digest) DO NOTHING"));
    let new = format().generate().unwrap();
    for limit in [0, sql::MAX_ACTIVE_LIMIT + 1] {
        let mode = CreateMode::AtMost(limit);
        let refused = sql::create("app-a", "user-1", &new, "CI", &NONE, mode, NOW);
        assert!(matches!(refused, Err(Error::InvalidInput)), "{limit}");
    }
}

#[test]
fn every_write_and_lookup_is_guarded_by_app_and_state() {
    assert!(
        sql::FIND_ACTIVE_TOKEN.contains("WHERE app = ?1 AND digest = ?2 AND revoked_at IS NULL")
    );
    assert!(sql::REVOKE_TOKEN.contains("WHERE id = ?1 AND app = ?2 AND principal = ?3"));
    assert!(sql::SET_TOKEN_PERMISSIONS.contains("WHERE id = ?1 AND app = ?2 AND principal = ?3"));
    assert!(sql::TOUCH_TOKEN.contains("AND revoked_at IS NULL"));
    assert!(sql::TOUCH_TOKEN.contains("last_used_at <= ?3 - ?4"));
    assert!(
        !sql::LIST_TOKENS.contains("digest"),
        "a list never returns a digest"
    );
    assert!(sql::REVOKE_REPLACED_TOKENS.contains("AND revoked_at IS NULL AND id <"));
    for statement in [
        sql::SET_TOKEN_PERMISSIONS,
        sql::REVOKE_TOKEN,
        sql::REVOKE_PRINCIPAL_TOKENS,
    ] {
        assert!(statement.ends_with("AND revoked_at IS NULL"), "{statement}");
        assert!(!statement.contains("DELETE"));
    }
}

#[test]
fn milliseconds_and_bad_scopes_are_refused() {
    let new = format().generate().unwrap();
    let millis = NOW * 1_000;
    let mode = CreateMode::Replace { newest_seen: None };
    let time = |result: Result<sql::Create<'_>, Error>| matches!(result, Err(Error::InvalidTime));
    assert!(time(sql::create(
        "app-a", "user-1", &new, "CI", &NONE, mode, millis
    )));
    assert!(time(sql::create(
        "app-a", "user-1", &new, "CI", &NONE, mode, -1
    )));
    assert!(matches!(
        sql::revoke("app-a", "user-1", 1, millis),
        Err(Error::InvalidTime)
    ));
    assert!(matches!(
        sql::revoke_all("app-a", "user-1", millis),
        Err(Error::InvalidTime)
    ));
    let input = |result: Result<sql::Create<'_>, Error>| matches!(result, Err(Error::InvalidInput));
    assert!(input(sql::create(
        "", "user-1", &new, "CI", &NONE, mode, NOW
    )));
    assert!(input(sql::create(
        "app-a", "a b", &new, "CI", &NONE, mode, NOW
    )));
    assert!(input(sql::create(
        "app-a", "user-1", &new, "", &NONE, mode, NOW
    )));
    assert!(input(sql::create(
        "app-a", "user-1", &new, "a\nb", &NONE, mode, NOW
    )));
    assert!(matches!(
        sql::revoke("app-a", "user-1", 0, NOW),
        Err(Error::InvalidInput)
    ));
    assert!(matches!(
        sql::revoke("app-a", "user-1", 1 << 53, NOW),
        Err(Error::InvalidInput)
    ));
    assert!(matches!(sql::list("app-a", ""), Err(Error::InvalidInput)));
}

#[test]
fn a_found_row_is_accepted_only_with_the_same_digest() {
    let presented = presented(&token());
    let find = sql::find_active("app-a", &presented).unwrap();
    let mut other = presented.digest;
    other[31] ^= 1;
    for digest in [other.to_vec(), presented.digest[..31].to_vec(), Vec::new()] {
        let refused = find.accepted(found(7, digest, None));
        assert!(matches!(refused, Err(Error::InvalidDigest)));
    }
    let bad_id = find.accepted(found(0, presented.digest.to_vec(), None));
    assert!(matches!(bad_id, Err(Error::InvalidInput)));
    let millis = find.accepted(found(7, presented.digest.to_vec(), Some(NOW * 1_000)));
    assert!(matches!(millis, Err(Error::InvalidTime)));
    let active = find
        .accepted(found(7, presented.digest.to_vec(), Some(NOW)))
        .unwrap();
    assert_eq!((active.id(), active.principal()), (7, "user-1"));
    assert_eq!(active.last_used_at(), Some(NOW));
}

#[test]
fn touch_is_skipped_inside_the_interval() {
    let presented = presented(&token());
    let find = sql::find_active("app-a", &presented).unwrap();
    let hour = TouchInterval::default();
    let active = |last| {
        find.accepted(found(7, presented.digest.to_vec(), last))
            .unwrap()
    };
    assert!(
        sql::touch("app-a", &active(None), hour, NOW)
            .unwrap()
            .is_some()
    );
    assert!(
        sql::touch("app-a", &active(Some(NOW - 3_599)), hour, NOW)
            .unwrap()
            .is_none()
    );
    let due = sql::touch("app-a", &active(Some(NOW - 3_600)), hour, NOW)
        .unwrap()
        .unwrap();
    assert!(matches!(due.params()[3], Value::Integer(3_600)));
    assert!(matches!(
        sql::touch("app-a", &active(None), hour, NOW * 1_000),
        Err(Error::InvalidTime)
    ));
}

#[test]
fn the_touch_interval_is_whole_seconds_in_range() {
    assert_eq!(
        TouchInterval::default(),
        TouchInterval::new(Duration::from_secs(3_600)).unwrap()
    );
    assert!(TouchInterval::new(Duration::from_secs(1)).is_ok());
    assert!(TouchInterval::new(sql::MAX_TOUCH_INTERVAL).is_ok());
    for bad in [
        Duration::ZERO,
        Duration::from_millis(1_500),
        sql::MAX_TOUCH_INTERVAL + Duration::from_secs(1),
        Duration::MAX,
    ] {
        assert_eq!(TouchInterval::new(bad), Err(Error::InvalidTime), "{bad:?}");
    }
}
