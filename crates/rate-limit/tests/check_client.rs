//! One limit for a route without a token: the client at one level, with
//! the failure rule of the level.

mod support;

use rate_limit::{ClientKey, Count, Level, OnFailure, Period, check_client};
use support::{Fake, run};

const PAGE: Level = Level::new("PAGE", 60, Period::Sixty, OnFailure::Refuse);
const FORM: Level = Level::new("FORM", 5, Period::Ten, OnFailure::Allow);

fn client() -> ClientKey {
    ClientKey::from_address(Some("2001:db8:1:2::9"))
}

/// The level and the `Retry-After` seconds, or `None` when allowed.
fn checked(fake: &Fake, level: &Level) -> Option<(&'static str, u32)> {
    run(check_client(fake, level, &client()))
        .err()
        .map(|refusal| (refusal.level(), refusal.retry_after_secs()))
}

#[test]
fn within_the_limit_is_allowed() {
    let fake = Fake::default();
    assert_eq!(checked(&fake, &PAGE), None);
}

#[test]
fn over_the_limit_is_refused_with_the_period() {
    let fake = Fake::answering(&[("PAGE", Count::Over), ("FORM", Count::Over)]);
    assert_eq!(checked(&fake, &PAGE), Some(("PAGE", 60)));
    assert_eq!(checked(&fake, &FORM), Some(("FORM", 10)));
}

#[test]
fn a_failure_is_allowed_at_a_level_that_allows() {
    let fake = Fake::answering(&[("FORM", Count::Failed)]);
    assert_eq!(checked(&fake, &FORM), None);
}

#[test]
fn a_failure_is_refused_at_a_level_that_refuses() {
    let fake = Fake::answering(&[("PAGE", Count::Failed)]);
    assert_eq!(checked(&fake, &PAGE), Some(("PAGE", 60)));
}

#[test]
fn only_the_client_is_counted_once_at_the_level() {
    let fake = Fake::default();
    let _ = checked(&fake, &PAGE);
    assert_eq!(
        fake.calls(),
        [("PAGE", "client:2001:db8:1:2::/64".to_owned())]
    );
}
