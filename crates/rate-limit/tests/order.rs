//! The order of the checks of one request, with a fake counter that
//! records its calls and a lookup that records whether it ran.

mod support;

use rate_limit::{
    Admitted, ClientKey, Count, Counter, Denied, Key, Level, Levels, OnFailure, Period, TokenKey,
    admit,
};
use std::cell::Cell;
use support::{Fake, run};

fn levels(on_failure: OnFailure) -> Levels {
    Levels {
        outer: Level::new("OUTER", 300, Period::Sixty, on_failure),
        anonymous: Level::new("ANONYMOUS", 20, Period::Ten, on_failure),
        token: Level::new("TOKEN", 100, Period::Sixty, on_failure),
    }
}

const CLIENT: &str = "client:203.0.113.7";

fn client() -> ClientKey {
    ClientKey::from_address(Some("203.0.113.7"))
}

/// The error of a host parser for a token of the wrong shape.
#[derive(Debug)]
struct Malformed;

/// What the host parser gives: no token, a token, or a malformed one.
type Presented = Result<Option<&'static str>, Malformed>;

const NONE: Presented = Ok(None);
const MALFORMED: Presented = Err(Malformed);

const fn token(text: &'static str) -> Presented {
    Ok(Some(text))
}

/// Runs `admit` with `presented`; the lookup finds `tok_1` for the token
/// "good", nothing for "bad" and fails for "broken". Returns whether it ran.
fn check(fake: &Fake, levels: &Levels, presented: Presented) -> (Outcome, bool) {
    let looked_up = Cell::new(false);
    let outcome = run(admit(fake, levels, &client(), presented, async |text| {
        looked_up.set(true);
        match text {
            "good" => Ok(Some((TokenKey::new("tok_1"), "account-1"))),
            "broken" => Err("database"),
            _ => Ok(None),
        }
    }));
    (outcome, looked_up.get())
}

type Outcome = Result<Admitted<&'static str>, Denied<&'static str>>;

/// The level and the `Retry-After` seconds of a refusal for a limit.
fn limited(outcome: &Outcome) -> Option<(&'static str, u32)> {
    match outcome {
        Err(Denied::Limited(refusal)) => Some((refusal.level(), refusal.retry_after_secs())),
        _ => None,
    }
}

#[test]
fn outer_refusal_stops_before_the_anonymous_level() {
    let fake = Fake::answering(&[("OUTER", Count::Over)]);
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), NONE);
    assert_eq!(limited(&outcome), Some(("OUTER", 60)));
    assert!(!looked_up);
    assert_eq!(fake.calls(), [("OUTER", CLIENT.to_owned())]);
}

#[test]
fn outer_refusal_stops_before_the_token_lookup() {
    let fake = Fake::answering(&[("OUTER", Count::Over)]);
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), token("good"));
    assert_eq!(limited(&outcome), Some(("OUTER", 60)));
    assert!(!looked_up, "no database lookup after an outer refusal");
    assert_eq!(fake.calls(), [("OUTER", CLIENT.to_owned())]);
}

#[test]
fn no_token_counts_the_client_at_outer_then_anonymous() {
    let fake = Fake::default();
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), NONE);
    assert_eq!(outcome, Ok(Admitted::Anonymous));
    assert!(!looked_up);
    assert_eq!(
        fake.calls(),
        [
            ("OUTER", CLIENT.to_owned()),
            ("ANONYMOUS", CLIENT.to_owned())
        ]
    );
}

#[test]
fn anonymous_refusal_has_the_seconds_of_its_period() {
    let fake = Fake::answering(&[("ANONYMOUS", Count::Over)]);
    let (outcome, _) = check(&fake, &levels(OnFailure::Refuse), NONE);
    assert_eq!(limited(&outcome), Some(("ANONYMOUS", 10)));
}

#[test]
fn a_found_token_counts_the_token_not_the_anonymous_level() {
    let fake = Fake::default();
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), token("good"));
    assert_eq!(outcome, Ok(Admitted::Token("account-1")));
    assert!(looked_up);
    assert_eq!(
        fake.calls(),
        [
            ("OUTER", CLIENT.to_owned()),
            ("TOKEN", "token:tok_1".to_owned())
        ]
    );
}

#[test]
fn a_found_token_over_its_level_is_refused() {
    let fake = Fake::answering(&[("TOKEN", Count::Over)]);
    let (outcome, _) = check(&fake, &levels(OnFailure::Refuse), token("good"));
    assert_eq!(limited(&outcome), Some(("TOKEN", 60)));
}

#[test]
fn an_unknown_token_is_its_own_refusal_and_never_anonymous() {
    let fake = Fake::default();
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), token("bad"));
    assert_eq!(outcome, Err(Denied::UnknownToken));
    assert!(looked_up);
    assert_eq!(fake.calls(), [("OUTER", CLIENT.to_owned())]);
}

#[test]
fn a_malformed_token_is_counted_at_outer_then_refused_without_a_lookup() {
    let fake = Fake::default();
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), MALFORMED);
    assert_eq!(outcome, Err(Denied::UnknownToken));
    assert!(!looked_up, "a malformed token is never looked up");
    assert_eq!(fake.calls(), [("OUTER", CLIENT.to_owned())]);
}

#[test]
fn a_flood_of_malformed_tokens_is_refused_at_the_outer_level() {
    let fake = Fake::answering(&[("OUTER", Count::Over)]);
    let (outcome, looked_up) = check(&fake, &levels(OnFailure::Refuse), MALFORMED);
    assert_eq!(limited(&outcome), Some(("OUTER", 60)));
    assert!(!looked_up);
}

#[test]
fn a_lookup_failure_is_given_back_and_counts_nothing_more() {
    let fake = Fake::default();
    let (outcome, _) = check(&fake, &levels(OnFailure::Refuse), token("broken"));
    assert_eq!(outcome, Err(Denied::Lookup("database")));
    assert_eq!(fake.calls(), [("OUTER", CLIENT.to_owned())]);
}

#[test]
fn a_counter_failure_refuses_at_a_level_that_refuses() {
    for (level, token, seconds) in [
        ("OUTER", NONE, 60),
        ("ANONYMOUS", NONE, 10),
        ("TOKEN", token("good"), 60),
    ] {
        let fake = Fake::answering(&[(level, Count::Failed)]);
        let (outcome, _) = check(&fake, &levels(OnFailure::Refuse), token);
        assert_eq!(limited(&outcome), Some((level, seconds)), "{level}");
    }
}

#[test]
fn a_counter_failure_allows_at_a_level_that_allows() {
    let all_fail = [
        ("OUTER", Count::Failed),
        ("ANONYMOUS", Count::Failed),
        ("TOKEN", Count::Failed),
    ];
    let fake = Fake::answering(&all_fail);
    let (outcome, _) = check(&fake, &levels(OnFailure::Allow), NONE);
    assert_eq!(outcome, Ok(Admitted::Anonymous));
    let fake = Fake::answering(&all_fail);
    let (outcome, _) = check(&fake, &levels(OnFailure::Allow), token("good"));
    assert_eq!(outcome, Ok(Admitted::Token("account-1")));
}

#[test]
fn the_choice_on_failure_is_per_level() {
    let mut mixed = levels(OnFailure::Allow);
    mixed.anonymous = Level::new("ANONYMOUS", 20, Period::Ten, OnFailure::Refuse);
    let fake = Fake::answering(&[("OUTER", Count::Failed), ("ANONYMOUS", Count::Failed)]);
    let (outcome, _) = check(&fake, &mixed, NONE);
    assert_eq!(limited(&outcome), Some(("ANONYMOUS", 10)));
}

#[test]
fn over_refuses_even_at_a_level_that_allows_failures() {
    let fake = Fake::answering(&[("OUTER", Count::Over)]);
    let (outcome, _) = check(&fake, &levels(OnFailure::Allow), NONE);
    assert_eq!(limited(&outcome), Some(("OUTER", 60)));
}

/// A counter with a `Send` future, as on a multi-threaded server.
struct Always;

impl Counter for Always {
    async fn count(&self, _level: &Level, _key: Key<'_>) -> Count {
        Count::Within
    }
}

#[test]
fn admit_is_send_with_a_send_counter() {
    fn send<F: Future + Send>(future: F) -> F::Output {
        run(future)
    }
    let levels = levels(OnFailure::Refuse);
    let outcome = send(admit(
        &Always,
        &levels,
        &client(),
        Ok::<_, Malformed>(Some("good")),
        async |_: &str| Ok::<_, ()>(Some((TokenKey::new("tok_1"), 1))),
    ));
    assert_eq!(outcome, Ok(Admitted::Token(1)));
}
