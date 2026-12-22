//! Every statement of the storage contract binds exactly its parameters.

use super::*;
use crate::sql::{self, SendSubject, SessionRotation, Statement};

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
    let (record, secrets, pending) = issued(&key);
    let Verdict::Proven(proposal) = try_code(&key, &record, secrets.code().unwrap(), 1_001) else {
        panic!("the right code is proven");
    };
    let digest = [1_u8; 32];
    let rotation = SessionRotation {
        new_token_digest: &digest,
        new_csrf_state: &digest,
        lifetime: SessionLifetime::new(Duration::from_secs(600)).unwrap(),
    };
    let send = SendSubject {
        limits: SendLimits::default(),
        address_digest: &digest,
        client_digest: &digest,
        network_digest: &digest,
    };
    let pending_digest = session_digest(pending.token());
    let code = sql::reserve_code("app-a", "sign-in", &pending_digest, "123456", 1_001).unwrap();
    let confirmation = confirmed(record.identifier(), "ab", "user-1");
    let link = sql::reserve_link("app-a", "sign-in", &confirmation, 1_001).unwrap();
    let mut statements: Vec<&Statement<'_>> = Vec::new();
    let issue_first = sql::issue(&record, &send, Some(&digest));
    let issue_again = sql::issue(&record, &send, None);
    let query = format!("id={}&token=ab", record.identifier());
    let confirm = sql::open_confirm("app-a", "sign-in", "GET", &query, 1_001).unwrap();
    let link_target = confirm.statement();
    let redeem = sql::redeem(proposal, &rotation);
    let redeem = redeem.statements();
    let signed_in = sql::select_signed_in_session("app-a", &digest, 1_001);
    let sign_out = sql::retire_session("app-a", &digest);
    let everywhere = sql::retire_principal_sessions("app-a", "user-1");
    let prune = sql::prune(1_000).unwrap();
    statements.extend(issue_first.iter().chain(&issue_again));
    statements.extend([code.statement(), link.statement(), &link_target, &signed_in]);
    statements.extend([&sign_out]);
    statements.extend(&everywhere);
    statements.extend(redeem.iter().chain(&prune));
    assert_eq!(statements.len(), 6 + 4 + 3 + 3 + prune.len());
    for statement in statements {
        assert_binds(statement);
    }
}

/// Every statement of the contract that writes or returns rows.
const STATEMENTS: &[&str] = &[
    sql::RECORD_SEND,
    sql::SUPERSEDE_CHALLENGES,
    sql::INSERT_CHALLENGE,
    sql::RESERVE_CODE_ATTEMPT,
    sql::RESERVE_LINK_ATTEMPT,
    sql::OPEN_CONFIRM,
    sql::CONSUME_CHALLENGE,
    sql::INSERT_SIGNED_IN_SESSION,
    sql::INSERT_AUTHENTICATION_CAUSE,
    sql::SELECT_SIGNED_IN_SESSION,
    sql::RETIRE_SESSION,
    sql::RETIRE_PRINCIPAL_SESSIONS,
    sql::CONSUME_PRINCIPAL_CHALLENGES,
    sql::PRUNE_CHALLENGES,
    sql::PRUNE_SENDS,
    sql::PRUNE_AUTHENTICATION_CAUSES,
    sql::PRUNE_BROWSER_SESSIONS,
];

#[test]
fn only_a_reservation_counts_an_attempt_and_none_takes_one_back() {
    let code = "SET attempts = attempts + 1";
    let link = "SET link_attempts = link_attempts + 1";
    for statement in STATEMENTS {
        // Every write of either counter is one of the two increments.
        let writes = statement.matches("attempts = ").count();
        let increments = statement.matches(code).count() + statement.matches(link).count();
        assert_eq!(writes, increments, "only increments: {statement}");
        let expected = match *statement {
            sql::RESERVE_CODE_ATTEMPT => (1, 0),
            sql::RESERVE_LINK_ATTEMPT => (0, 1),
            _ => (0, 0),
        };
        let found = (
            statement.matches(code).count(),
            statement.matches(link).count(),
        );
        assert_eq!(found, expected, "{statement}");
    }
    assert!(sql::RESERVE_CODE_ATTEMPT.contains("AND attempts < attempt_limit"));
    assert!(sql::RESERVE_LINK_ATTEMPT.contains("AND link_attempts < link_attempt_limit"));
    for reservation in [sql::RESERVE_CODE_ATTEMPT, sql::RESERVE_LINK_ATTEMPT] {
        assert!(reservation.contains("reservation = ?"));
    }
}

#[test]
fn only_a_reservation_returns_a_proof_digest() {
    for statement in STATEMENTS {
        let returns_digest = statement
            .split("RETURNING")
            .nth(1)
            .is_some_and(|returned| returned.contains("_digest AS digest"))
            || (statement.starts_with("SELECT")
                && (statement.contains("code_digest") || statement.contains("link_digest")));
        let is_reservation =
            *statement == sql::RESERVE_CODE_ATTEMPT || *statement == sql::RESERVE_LINK_ATTEMPT;
        assert_eq!(returns_digest, is_reservation, "{statement}");
    }
    assert!(sql::RESERVE_CODE_ATTEMPT.contains("session_digest = ?3"));
    assert!(sql::RESERVE_LINK_ATTEMPT.contains("principal = ?4"));
    assert!(sql::RESERVE_LINK_ATTEMPT.contains("AND confirm_digest = ?7"));
    assert!(sql::RESERVE_LINK_ATTEMPT.contains("confirm_digest = NULL"));
}
