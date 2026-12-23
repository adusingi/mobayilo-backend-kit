//! The pages of confirmed subscribers, the counts, the forget and the
//! prune.

use super::*;
use newsletter::sql::MAX_PAGE_ROWS;

/// Inserts `count` rows of `list` in `state` directly, from id `first`.
async fn fill(pool: &SqlitePool, list: &str, state: &str, count: i64, offset: i64) {
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1) \
         INSERT INTO newsletter_subscribers \
         (list, address, mailbox, state, consent, source, sent_at_1, token_at, created_at, \
         confirmed_at, unsubscribed_at) \
         SELECT ?2, 'p' || (i + ?4) || '@example.com', 'p' || (i + ?4) || '@example.com', ?3, \
         'v1', 'test', ?5, ?5, ?5, CASE WHEN ?3 = 'confirmed' THEN ?5 END, \
         CASE WHEN ?3 = 'unsubscribed' THEN ?5 END FROM n",
    )
    .bind(count)
    .bind(list)
    .bind(state)
    .bind(offset)
    .bind(NOW)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn pages_read_every_confirmed_subscriber_once() {
    let fixture = Fixture::new("pages").await;
    let pool = &fixture.first;
    fill(pool, LIST, "confirmed", 1_500, 0).await;
    fill(pool, LIST, "pending", 300, 10_000).await;
    fill(pool, LIST, "unsubscribed", 200, 20_000).await;
    fill(pool, "offers", "confirmed", 100, 30_000).await;
    fill(pool, LIST, "confirmed", 1_000, 40_000).await;
    let (mut after, mut seen, mut pages) = (0, Vec::new(), 0);
    loop {
        let page = sql::confirmed_page(LIST, after, MAX_PAGE_ROWS).unwrap();
        let rows: Vec<(i64, String, Option<String>)> = crate::bound(&page)
            .fetch_all(pool)
            .await
            .unwrap()
            .iter()
            .map(|row| {
                use sqlx::Row;
                (row.get(0), row.get(1), row.get(2))
            })
            .collect();
        let Some(last) = rows.last() else { break };
        assert!(rows.len() <= MAX_PAGE_ROWS as usize);
        after = last.0;
        pages += 1;
        seen.extend(rows.into_iter().map(|(id, address, _)| (id, address)));
    }
    assert_eq!((seen.len(), pages), (2_500, 3));
    assert!(
        seen.windows(2).all(|pair| pair[0].0 < pair[1].0),
        "by id, each once"
    );
    let first_ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM newsletter_subscribers WHERE list = 'news' AND state = 'confirmed' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        seen.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        first_ids
    );
}

#[tokio::test]
async fn one_statement_counts_every_state() {
    let fixture = Fixture::new("counts").await;
    let pool = &fixture.first;
    fill(pool, LIST, "confirmed", 30, 0).await;
    fill(pool, LIST, "pending", 20, 100).await;
    fill(pool, LIST, "unsubscribed", 10, 200).await;
    fill(pool, "offers", "confirmed", 5, 300).await;
    let count = sql::count_by_state(LIST).unwrap();
    let counts: Vec<(String, i64)> = sqlx::query_as(count.sql())
        .bind(LIST)
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(
        counts,
        [
            ("confirmed".into(), 30),
            ("pending".into(), 20),
            ("unsubscribed".into(), 10)
        ]
    );
}

#[tokio::test]
async fn forget_deletes_the_address_in_every_list_and_nothing_else() {
    let fixture = Fixture::new("forget").await;
    let pool = &fixture.first;
    sign_up(pool, "ana@example.com", Some("Ana"), NOW)
        .await
        .unwrap();
    sign_up_to(pool, "offers", "ana@example.com", None, NOW)
        .await
        .unwrap();
    sign_up(pool, "bob@example.com", None, NOW).await.unwrap();
    let forget = sql::forget("ANA@example.com").unwrap();
    assert_eq!(execute(pool, &forget.statement()).await.unwrap(), 2);
    let left: Vec<String> = sqlx::query_scalar("SELECT address FROM newsletter_subscribers")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(left, ["bob@example.com"]);
    assert_eq!(execute(pool, &forget.statement()).await.unwrap(), 0);
}

#[tokio::test]
async fn the_prune_deletes_only_pending_rows_older_than_30_days() {
    let fixture = Fixture::new("prune").await;
    let pool = &fixture.first;
    let old = NOW - 30 * 86_400;
    sign_up(pool, "old@example.com", None, old - 1)
        .await
        .unwrap();
    let kept = sign_up(pool, "edge@example.com", None, old).await.unwrap();
    let confirmed = sign_up(pool, "fan@example.com", None, old - 10)
        .await
        .unwrap();
    assert_eq!(
        confirm_post(pool, &confirmed, old).await,
        ConfirmDecision::Confirmed
    );
    assert_eq!(execute(pool, &sql::prune(NOW).unwrap()).await.unwrap(), 1);
    assert_eq!(row(pool, "old@example.com").await, None);
    assert!(row(pool, "edge@example.com").await.is_some());
    assert_eq!(row(pool, "fan@example.com").await.unwrap().1, "confirmed");
    // The longest policy: a link of 30 days still works until the prune.
    let longest = ConfirmPolicy::new(sql::MAX_VALID_DAYS).unwrap();
    let link = ConfirmLink::read(&format!("t={kept}")).unwrap();
    let consent = Consent::new(None, "v1").unwrap();
    let batch = sql::confirm(&KEYS, LIST, &link, &consent, "POST", longest, NOW - 1).unwrap();
    assert_eq!(confirm(pool, &batch).await, ConfirmDecision::Confirmed);
}
