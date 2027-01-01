//! A record holds what the host gave, and a strange text never loses it.

use super::*;
use agent_activity::{Error, MAX_ID, MAX_NAME_BYTES, MAX_TARGET_BYTES, MAX_WORD_BYTES};

#[tokio::test]
async fn a_record_comes_back_whole() {
    let pool = database().await;
    add(&pool, ACTION).await;
    let list = sql::list("notes", "ana", None, 10).unwrap();
    let rows = rows(&pool, &list).await;
    let [row] = &rows[..] else { panic!("one row") };
    let numbers = ["id", "at", "token_id"].map(|name| row.get::<i64, _>(name));
    assert_eq!(numbers, [1, NOW, 7]);
    let texts = [
        "token_name",
        "tool",
        "interface",
        "outcome",
        "effect",
        "target",
    ];
    let texts = texts.map(|name| row.get::<String, _>(name));
    assert_eq!(
        texts,
        ["Laptop", "save_note", "mcp", "ok", "change", "note:12"]
    );
}

#[tokio::test]
async fn each_effect_is_stored_and_the_table_refuses_another_text() {
    let pool = database().await;
    for (effect, text) in [
        (Effect::Read, "read"),
        (Effect::Change, "change"),
        (Effect::Publish, "publish"),
    ] {
        add(&pool, Action { effect, ..ACTION }).await;
        let newest = rows(&pool, &sql::list("notes", "ana", None, 1).unwrap()).await;
        assert_eq!(newest[0].get::<String, _>("effect"), text);
    }
    for wrong in ["effect = 'delete'", "at = -1"] {
        let update = format!("UPDATE agent_activity SET {wrong}");
        let update = sqlx::query(AssertSqlSafe(update)).execute(&pool).await;
        assert!(update.is_err(), "{wrong}");
    }
}

#[tokio::test]
async fn no_target_is_null() {
    let pool = database().await;
    for target in [None, Some("")] {
        add(&pool, Action { target, ..ACTION }).await;
    }
    let found = rows(&pool, &sql::list("notes", "ana", None, 9).unwrap()).await;
    assert_eq!(found.len(), 2);
    for row in found {
        assert_eq!(row.get::<Option<String>, _>("target"), None);
    }
}

#[tokio::test]
async fn a_strange_text_is_cut_and_cleaned_and_the_record_stays() {
    let pool = database().await;
    let long = format!("a\0\u{202e}{}", "\u{e9}".repeat(2_000));
    let strange = Action {
        token_name: &long,
        tool: &long,
        interface: &long,
        outcome: &long,
        target: Some(&long),
        ..ACTION
    };
    add(&pool, strange).await;
    let found = rows(&pool, &sql::list("notes", "ana", None, 9).unwrap()).await;
    for (column, max) in [
        ("token_name", MAX_NAME_BYTES),
        ("tool", MAX_WORD_BYTES),
        ("interface", MAX_WORD_BYTES),
        ("outcome", MAX_WORD_BYTES),
        ("target", MAX_TARGET_BYTES),
    ] {
        let text: String = found[0].get(column);
        assert!(text.len() <= max && text.len() > max - 4, "{column}");
        assert!(text.starts_with("a\u{fffd}\u{fffd}\u{e9}"), "{column}");
        assert!(text.ends_with('\u{2026}'), "{column}");
    }
}

#[test]
fn a_wrong_who_or_when_is_an_error() {
    let refused = |action| sql::insert(&action).err();
    let input = Some(Error::InvalidInput);
    for bad in ["", "a b", "\u{e9}"] {
        assert_eq!(refused(Action { app: bad, ..ACTION }), input);
        let principal = bad;
        assert_eq!(
            refused(Action {
                principal,
                ..ACTION
            }),
            input
        );
    }
    for token_id in [0, -1, MAX_ID + 1] {
        assert_eq!(refused(Action { token_id, ..ACTION }), input);
    }
    for at in [-1, NOW * 1_000] {
        assert_eq!(refused(Action { at, ..ACTION }), Some(Error::InvalidTime));
    }
}

#[tokio::test]
async fn a_batch_keeps_the_change_and_its_record_together() {
    let pool = database().await;
    let notes = "CREATE TABLE notes (id INTEGER PRIMARY KEY, text TEXT NOT NULL)";
    sqlx::raw_sql(notes).execute(&pool).await.unwrap();
    let record = sql::insert(&ACTION).unwrap();
    for (broken, expected) in [(true, 0), (false, 1)] {
        if broken {
            let away = "ALTER TABLE agent_activity RENAME TO away";
            sqlx::raw_sql(away).execute(&pool).await.unwrap();
        }
        let mut batch = pool.begin().await.unwrap();
        let change = sqlx::query("INSERT INTO notes (id, text) VALUES (12, 'x')");
        change.execute(&mut *batch).await.unwrap();
        let insert = bound(record.sql().to_owned(), &record);
        match insert.execute(&mut *batch).await {
            Ok(_) => batch.commit().await.unwrap(),
            Err(_) => batch.rollback().await.unwrap(),
        }
        if broken {
            let back = "ALTER TABLE away RENAME TO agent_activity";
            sqlx::raw_sql(back).execute(&pool).await.unwrap();
        }
        let notes: i64 = sqlx::query_scalar("SELECT count(*) FROM notes")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            (notes, stored(&pool).await.len()),
            (expected, expected as usize)
        );
    }
}
