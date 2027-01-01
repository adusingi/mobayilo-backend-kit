//! One principal cannot act on the token of another, and a token works
//! only in its own app.

use super::*;
use crate::{authenticate, revoke, revoke_all};
use api_tokens::Error;
use api_tokens::sql::TouchInterval;

#[tokio::test]
async fn one_principal_cannot_revoke_the_token_of_another() {
    let fixture = Fixture::new("other-principal").await;
    let token = made(&fixture.first, APP, "user-1", CreateMode::AtMost(5)).await;
    let id = active(&fixture.first, APP, token.reveal())
        .await
        .unwrap()
        .id();
    assert_eq!(
        revoke(&fixture.first, APP, "user-2", id, NOW)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        revoke(&fixture.first, "app-b", "user-1", id, NOW)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        revoke_all(&fixture.first, APP, "user-2", NOW)
            .await
            .unwrap(),
        0
    );
    assert!(active(&fixture.first, APP, token.reveal()).await.is_some());
    assert!(
        crate::list_tokens(&fixture.first, APP, "user-2")
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        revoke(&fixture.first, APP, "user-1", id, NOW)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        revoke(&fixture.first, APP, "user-1", id, NOW)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn a_token_of_another_app_is_not_found() {
    let fixture = Fixture::new("other-app").await;
    let token = made(&fixture.first, "app-b", "user-1", CreateMode::AtMost(5)).await;
    assert!(active(&fixture.first, APP, token.reveal()).await.is_none());
    let found = active(&fixture.first, "app-b", token.reveal())
        .await
        .unwrap();
    assert_eq!(found.principal(), "user-1");
}

#[tokio::test]
async fn revoke_all_ends_every_token_of_the_principal_only() {
    let fixture = Fixture::new("revoke-all").await;
    let mode = CreateMode::AtMost(5);
    let first = made(&fixture.first, APP, "user-1", mode).await;
    let second = made(&fixture.first, APP, "user-1", mode).await;
    let other = made(&fixture.first, APP, "user-2", mode).await;
    assert_eq!(
        revoke_all(&fixture.first, APP, "user-1", NOW)
            .await
            .unwrap(),
        2
    );
    assert!(active(&fixture.first, APP, first.reveal()).await.is_none());
    assert!(active(&fixture.first, APP, second.reveal()).await.is_none());
    assert!(active(&fixture.first, APP, other.reveal()).await.is_some());
    let listed = crate::list_tokens(&fixture.first, APP, "user-1")
        .await
        .unwrap();
    assert_eq!(listed.len(), 2, "revoked rows stay listed");
    assert_eq!(listed[0].hint, second.hint().as_str(), "newest first");
}

#[tokio::test]
async fn a_malformed_token_is_refused_before_any_lookup() {
    let fixture = Fixture::new("malformed").await;
    fixture.first.close().await;
    let every = TouchInterval::default();
    for (authorization, key) in [
        (Some("Bearer app_live_short"), None),
        (None, Some("app_live_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")),
        (Some("Bearer"), None),
    ] {
        let refused = authenticate(
            &fixture.first,
            format(),
            APP,
            authorization,
            key,
            every,
            NOW,
        )
        .await;
        assert_eq!(
            refused.err(),
            Some(crate::HostError::Refused(Error::MalformedToken))
        );
    }
    let none = authenticate(&fixture.first, format(), APP, None, None, every, NOW).await;
    assert!(matches!(none, Ok(None)), "no token: no lookup, no error");
}

#[tokio::test]
async fn a_found_token_has_its_owner_and_its_name() {
    let fixture = Fixture::new("name").await;
    let pool = &fixture.first;
    let mode = CreateMode::AtMost(5);
    for name in ["Laptop \u{e9}", "Night job"] {
        let (_, token) = create_token(pool, format(), APP, "user-1", name, &NONE, mode, NOW)
            .await
            .unwrap()
            .unwrap();
        let found = active(pool, APP, token.reveal()).await.unwrap();
        assert_eq!((found.principal(), found.name()), ("user-1", name));
    }
}
