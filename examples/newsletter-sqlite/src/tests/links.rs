//! The pages of the links (a `GET` changes nothing), links of another list,
//! of a forgotten person, and an id that could come back after a delete.

use super::*;

#[tokio::test]
async fn the_get_of_both_pages_changes_nothing() {
    let fixture = Fixture::new("get").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    let (before, writes) = (snapshot(pool).await, changes(pool).await);
    // What a host does on a GET: read the link and show the page.
    let link = ConfirmLink::read(&format!("utm=x&t={token}")).unwrap();
    let policy = ConfirmPolicy::DEFAULT;
    let consent = Consent::new(None, "v1").unwrap();
    assert!(sql::confirm(&KEYS, LIST, &link, &consent, "GET", policy, NOW + 1).is_err());
    assert!(matches!(
        confirm_get(pool, &token, NOW + 1).await,
        ConfirmPageDecision::Ask { name: None }
    ));
    let unsubscribe = UnsubscribeLink::read(&KEYS, LIST, &unsubscribe_query(id)).unwrap();
    assert!(sql::unsubscribe(&unsubscribe, "GET", NOW + 1).is_err());
    assert!(sql::unsubscribe(&unsubscribe, "HEAD", NOW + 1).is_err());
    assert_eq!(
        (snapshot(pool).await, changes(pool).await),
        (before, writes)
    );
}

#[tokio::test]
async fn a_link_of_another_list_or_another_id_is_refused() {
    let fixture = Fixture::new("other-list").await;
    let pool = &fixture.first;
    sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    let token = sign_up_to(pool, "offers", "ana@example.com", None, NOW)
        .await
        .unwrap();
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    // The confirmation token of "offers" on the page of "news".
    assert_eq!(
        confirm_post(pool, &token, NOW + 1).await,
        ConfirmDecision::LinkDoesNotWork
    );
    // The unsubscribe link of "news" on the page of "offers", and a
    // signature of one id with another.
    let query = unsubscribe_query(id);
    assert!(UnsubscribeLink::read(&KEYS, "offers", &query).is_err());
    let signature = query.split_once('.').unwrap().1;
    assert!(UnsubscribeLink::read(&KEYS, LIST, &format!("t={}.{signature}", id + 1)).is_err());
}

#[tokio::test]
async fn the_old_links_of_a_forgotten_person_change_nothing() {
    let fixture = Fixture::new("forgotten").await;
    let pool = &fixture.first;
    let token = sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    sign_up(pool, "bob@example.com", None, NOW).await.unwrap();
    let (id, _, _) = row(pool, "ana@example.com").await.unwrap();
    let forget = sql::forget("ana@example.com").unwrap();
    assert_eq!(execute(pool, &forget.statement()).await.unwrap(), 1);
    let before = snapshot(pool).await;
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(id), NOW + 1).await,
        UnsubscribeDecision::NoSuchSubscription
    );
    assert_eq!(
        confirm_post(pool, &token, NOW + 2).await,
        ConfirmDecision::LinkDoesNotWork
    );
    assert_eq!(snapshot(pool).await, before);
}

#[tokio::test]
async fn an_id_is_never_used_again_after_a_delete() {
    let fixture = Fixture::new("id-reuse").await;
    let pool = &fixture.first;
    sign_up(pool, "ana@example.com", None, NOW).await.unwrap();
    sign_up(pool, "bob@example.com", None, NOW).await.unwrap();
    // Bob has the highest id; without AUTOINCREMENT SQLite gives it again.
    let (bob, _, _) = row(pool, "bob@example.com").await.unwrap();
    let forget = sql::forget("bob@example.com").unwrap();
    execute(pool, &forget.statement()).await.unwrap();
    let token = sign_up(pool, "cleo@example.com", None, NOW).await.unwrap();
    confirm_post(pool, &token, NOW + 1).await;
    let (cleo, _, _) = row(pool, "cleo@example.com").await.unwrap();
    assert!(cleo > bob, "{cleo} > {bob}");
    // Bob's old link changes nothing for Cleo.
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(bob), NOW + 2).await,
        UnsubscribeDecision::NoSuchSubscription
    );
    assert_eq!(row(pool, "cleo@example.com").await.unwrap().1, "confirmed");
}

#[tokio::test]
async fn the_statements_also_check_the_list_of_the_row() {
    let fixture = Fixture::new("list-guard").await;
    let pool = &fixture.first;
    // A row of "offers", and a valid "news" link for its id: the SQL
    // changes nothing, also if the signature were wrongly accepted.
    sign_up_to(pool, "offers", "ana@example.com", None, NOW)
        .await
        .unwrap();
    let id: i64 = sqlx::query_scalar("SELECT id FROM newsletter_subscribers")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(
        unsubscribe_post(pool, &unsubscribe_query(id), NOW + 1).await,
        UnsubscribeDecision::NoSuchSubscription
    );
    // A "news" token whose row moved to "offers": the confirm changes
    // nothing.
    let token = sign_up(pool, "bob@example.com", None, NOW).await.unwrap();
    sqlx::query(
        "UPDATE newsletter_subscribers SET list = 'offers' WHERE address = 'bob@example.com'",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        confirm_post(pool, &token, NOW + 2).await,
        ConfirmDecision::LinkDoesNotWork
    );
    let states: Vec<String> =
        sqlx::query_scalar("SELECT state FROM newsletter_subscribers ORDER BY id")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(states, ["pending", "pending"]);
    // A confirmed "news" token whose row moved to "offers": not "already
    // confirmed".
    let token = sign_up(pool, "cleo@example.com", None, NOW).await.unwrap();
    assert_eq!(
        confirm_post(pool, &token, NOW + 3).await,
        ConfirmDecision::Confirmed
    );
    sqlx::query(
        "UPDATE newsletter_subscribers SET list = 'offers' WHERE address = 'cleo@example.com'",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        confirm_post(pool, &token, NOW + 4).await,
        ConfirmDecision::LinkDoesNotWork
    );
}
