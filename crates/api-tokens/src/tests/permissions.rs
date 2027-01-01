//! Permissions: which names are accepted, that a damaged stored text gives
//! nothing, and that a name is only a name.

use super::*;
use crate::sql::{self, CreateMode, FoundRow, Value};
use crate::{Error, MAX_PERMISSION_BYTES, MAX_PERMISSIONS, Permissions};

const NOW: i64 = 1_766_000_000;

fn permissions(names: &[&str]) -> Permissions {
    Permissions::new(names).unwrap()
}

/// The token of a found row whose column `permissions` holds `stored`.
fn token_with(stored: &str) -> sql::ActiveToken {
    let presented = presented(&token());
    let row = FoundRow {
        id: 7,
        principal: "user-1".to_owned(),
        name: "CI".to_owned(),
        digest: presented.digest.to_vec(),
        last_used_at: None,
        permissions: stored.to_owned(),
    };
    let find = sql::find_active("app-a", &presented).unwrap();
    find.accepted(row).unwrap()
}

#[test]
fn a_set_is_stored_sorted_with_single_spaces_and_no_repeat() {
    let set = permissions(&["write", "site:blog", "read", "write"]);
    assert_eq!(set.as_str(), "read site:blog write");
    assert_eq!(
        set.names().collect::<Vec<_>>(),
        ["read", "site:blog", "write"]
    );
    assert_eq!(Permissions::from_stored(set.as_str()), set);
    let none = Permissions::new([""; 0]).unwrap();
    assert!(none.is_empty() && !set.is_empty());
    assert_eq!((none.as_str(), none.names().count()), ("", 0));
    assert_eq!(none, Permissions::default());
}

#[test]
fn a_name_has_only_the_allowed_characters_and_length() {
    let longest = "a".repeat(MAX_PERMISSION_BYTES);
    assert!(Permissions::new(["az09-_:", &longest]).is_ok());
    let too_long = "a".repeat(MAX_PERMISSION_BYTES + 1);
    for bad in [
        "",
        " ",
        "a b",
        "Read",
        "caf\u{e9}",
        "a\"b",
        "a,b",
        "*",
        "a.b",
        "a\n",
        &too_long,
    ] {
        let refused = Permissions::new(["read", bad]);
        assert_eq!(refused, Err(Error::InvalidInput), "{bad:?}");
    }
}

#[test]
fn a_set_has_a_highest_number_of_different_names() {
    let mut names: Vec<String> = (0..MAX_PERMISSIONS).map(|n| format!("p{n}")).collect();
    names.push("p0".to_owned());
    assert_eq!(
        Permissions::new(&names).unwrap().names().count(),
        MAX_PERMISSIONS
    );
    names.push("one-more".to_owned());
    assert_eq!(Permissions::new(&names), Err(Error::InvalidInput));
}

#[test]
fn the_longest_set_can_be_stored_and_read_back() {
    let names = (0..MAX_PERMISSIONS).map(|n| format!("{n:0>MAX_PERMISSION_BYTES$}"));
    let set = Permissions::new(names).unwrap();
    assert_eq!(Permissions::from_stored(set.as_str()), set);
}

#[test]
fn a_damaged_stored_text_gives_no_permission_at_all() {
    let too_many: Vec<String> = (10..11 + MAX_PERMISSIONS).map(|n| n.to_string()).collect();
    let too_many = too_many.join(" ");
    let long_name = format!("{} read", "a".repeat(MAX_PERMISSION_BYTES + 1));
    for damaged in [
        " read",
        "read ",
        "read  write",
        "read\twrite",
        "read\nwrite",
        "read,write",
        "read WRITE",
        "read write\0",
        "write read",
        "read read",
        "read *",
        "[\"read\"]",
        &too_many,
        &long_name,
    ] {
        let set = Permissions::from_stored(damaged);
        assert!(set.is_empty(), "{damaged:?}");
        let token = token_with(damaged);
        assert!(!token.allows("read"), "{damaged:?}");
        assert!(!token.allows("10"), "{damaged:?}");
    }
}

#[test]
fn a_name_is_only_a_name() {
    let token = token_with("site:blog write");
    assert!(token.allows("write") && token.allows("site:blog"));
    assert_eq!(token.permissions().as_str(), "site:blog write");
    for other in [
        "read",
        "site",
        "site:",
        "blog",
        "writ",
        "write2",
        "WRITE",
        "*",
        "",
        " ",
        "site:blog write",
    ] {
        assert!(!token.allows(other), "{other:?}");
    }
    let none = token_with("");
    assert!(none.permissions().is_empty());
    assert!(!none.allows("") && !none.allows("read"));
}

#[test]
fn a_create_stores_the_permissions_that_it_was_given() {
    let new = format().generate().unwrap();
    let set = permissions(&["write", "read"]);
    for mode in [
        CreateMode::AtMost(3),
        CreateMode::Replace { newest_seen: None },
    ] {
        let create = sql::create("app-a", "user-1", &new, "CI", &set, mode, NOW).unwrap();
        let bound = &create.statements()[0].params()[6];
        assert!(matches!(bound, Value::Text("read write")), "{mode:?}");
    }
}

#[test]
fn a_change_needs_a_good_id_app_and_principal() {
    let set = permissions(&["read"]);
    let change = |app, principal, id| sql::set_permissions(app, principal, id, &set).err();
    assert_eq!(change("app-a", "user-1", 7), None);
    for id in [0, -1, 1 << 53] {
        assert_eq!(change("app-a", "user-1", id), Some(Error::InvalidInput));
    }
    assert_eq!(change("", "user-1", 7), Some(Error::InvalidInput));
    assert_eq!(change("app-a", "", 7), Some(Error::InvalidInput));
}
