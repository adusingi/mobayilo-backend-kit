//! The reader of a create (review 20, L1 and M3): result 0 for both modes,
//! one slice per statement, and the lookup of the new token by its digest.

use super::*;
use crate::Error;
use crate::sql::{self, CreateMode, Value};

const NOW: i64 = 1_766_000_000;

#[test]
fn the_reader_needs_one_result_per_statement_and_reads_result_zero() {
    let new = format().generate().unwrap();
    let none = crate::Permissions::default();
    for mode in [
        CreateMode::AtMost(3),
        CreateMode::Replace {
            newest_seen: Some(4),
        },
    ] {
        let create = sql::create("app-a", "user-1", &new, "CI", &none, mode, NOW).unwrap();
        let count = create.statements().len();
        let mut ids: Vec<&[i64]> = vec![&[]; count];
        assert_eq!(create.stored_id(&ids), Ok(None), "{mode:?}");
        ids[0] = &[9];
        assert_eq!(create.stored_id(&ids), Ok(Some(9)), "{mode:?}");
        ids[0] = &[9, 10];
        assert_eq!(create.stored_id(&ids), Err(Error::InvalidInput));
        ids[0] = &[0];
        assert_eq!(
            create.stored_id(&ids),
            Err(Error::InvalidInput),
            "an id is at least 1"
        );
        assert_eq!(
            create.stored_id(&ids[..count - 1]),
            Err(Error::InvalidInput)
        );
        assert_eq!(
            create.stored_id(&vec![&[9][..]; count + 1]),
            Err(Error::InvalidInput)
        );
    }
}

#[test]
fn the_lookup_of_the_new_token_binds_its_digest_and_scope() {
    let new = format().generate().unwrap();
    let none = crate::Permissions::default();
    let create = sql::create(
        "app-a",
        "user-1",
        &new,
        "CI",
        &none,
        CreateMode::AtMost(3),
        NOW,
    )
    .unwrap();
    let find = create.find_new();
    assert_eq!(find.sql(), sql::FIND_NEW_TOKEN);
    assert!(sql::FIND_NEW_TOKEN.ends_with("AND digest = ?3 AND revoked_at IS NULL"));
    let params = find.params();
    assert!(matches!(params[0], Value::Text("app-a")));
    assert!(matches!(params[1], Value::Text("user-1")));
    assert!(matches!(params[2], Value::Blob(digest) if digest == new.digest));
    assert_eq!(create.found_new_id(&[]), Ok(None));
    assert_eq!(create.found_new_id(&[7]), Ok(Some(7)));
    assert_eq!(create.found_new_id(&[7, 8]), Err(Error::InvalidInput));
}
