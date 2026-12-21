//! Every statement of the storage contract binds exactly its parameters.

use super::*;
use crate::sql::{self, SessionRotation, Statement};

/// The highest `?N` in the SQL text.
fn highest_parameter(sql: &str) -> usize {
    let bytes = sql.as_bytes();
    let mut highest = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'?' {
            let digits: String = bytes[index + 1..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .map(|byte| char::from(*byte))
                .collect();
            assert!(!digits.is_empty(), "every parameter is numbered");
            highest = highest.max(digits.parse().unwrap());
        }
    }
    highest
}

fn assert_binds(statement: &Statement<'_>) {
    let highest = highest_parameter(statement.sql());
    assert_eq!(statement.params().len(), highest, "{}", statement.sql());
    for number in 1..=highest {
        assert!(
            statement.sql().contains(&format!("?{number} "))
                || statement.sql().contains(&format!("?{number})"))
                || statement.sql().contains(&format!("?{number},"))
                || statement.sql().ends_with(&format!("?{number}")),
            "?{number} is unused in {}",
            statement.sql()
        );
    }
}

#[test]
fn every_builder_binds_every_numbered_parameter() {
    let key = keys(40);
    let (record, _) = issue(
        &key,
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap();
    let Transition::Invalid {
        expected_revision, ..
    } = evaluate(
        &key,
        &record,
        "app-a",
        "sign-in",
        record.identifier(),
        Proof::Code("abc"),
        1_001,
    )
    else {
        panic!("a malformed code is a wrong attempt");
    };
    let (other, secrets) = issue(
        &key,
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap();
    let Transition::Proven(proposal) = evaluate(
        &key,
        &other,
        "app-a",
        "sign-in",
        other.identifier(),
        Proof::Code(secrets.code()),
        1_001,
    ) else {
        panic!("the right code is proven");
    };
    let digest = [1_u8; 32];
    let rotation = SessionRotation {
        current_token_digest: &digest,
        new_token_digest: &digest,
        new_csrf_state: &digest,
        requested_expires_at: 2_000,
    };
    let mut statements: Vec<Statement<'_>> = Vec::new();
    statements.extend(sql::issue(&record, 1_000));
    statements.push(sql::select_challenge(
        "app-a",
        "sign-in",
        record.identifier(),
    ));
    statements.push(sql::record_wrong_attempt(&record, expected_revision, 1_001));
    statements.extend(sql::redeem(&other, &proposal, &rotation));
    statements.push(sql::insert_browser_session(
        "app-a", "user-1", &digest, &digest, true, 2_000,
    ));
    statements.push(sql::select_signed_in_session("app-a", &digest, 1_001));
    statements.push(sql::record_send(
        SendLimits::default(),
        "app-a",
        &digest,
        &digest,
        1_000,
    ));
    statements.extend(sql::prune(1_000));
    assert_eq!(statements.len(), 13);
    for statement in &statements {
        assert_binds(statement);
    }
}
