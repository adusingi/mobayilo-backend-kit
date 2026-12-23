//! One limit for a whole network: the network key at one level, with the
//! one failure rule of the crate (the same as `check_client`).

mod support;

use rate_limit::{Count, Key, Level, NetworkKey, OnFailure, Period, check_network};
use support::{Fake, run};

const NETWORK: Level = Level::new("NETWORK", 20, Period::Sixty, OnFailure::Refuse);
const LENIENT: Level = Level::new("LENIENT", 20, Period::Ten, OnFailure::Allow);

fn network() -> NetworkKey {
    NetworkKey::from_address(Some("2001:db8:1:2::9"))
}

/// The level and the `Retry-After` seconds, or `None` when allowed.
fn checked(fake: &Fake, level: &Level) -> Option<(&'static str, u32)> {
    run(check_network(fake, level, &network()))
        .err()
        .map(|refusal| (refusal.level(), refusal.retry_after_secs()))
}

#[test]
fn within_the_limit_is_allowed() {
    assert_eq!(checked(&Fake::default(), &NETWORK), None);
}

#[test]
fn over_the_limit_is_refused_with_the_period() {
    let fake = Fake::answering(&[("NETWORK", Count::Over), ("LENIENT", Count::Over)]);
    assert_eq!(checked(&fake, &NETWORK), Some(("NETWORK", 60)));
    assert_eq!(checked(&fake, &LENIENT), Some(("LENIENT", 10)));
}

#[test]
fn a_failure_follows_the_level() {
    let fake = Fake::answering(&[("NETWORK", Count::Failed), ("LENIENT", Count::Failed)]);
    assert_eq!(checked(&fake, &NETWORK), Some(("NETWORK", 60)));
    assert_eq!(checked(&fake, &LENIENT), None);
}

#[test]
fn the_network_is_counted_once_with_its_own_key() {
    let fake = Fake::default();
    let _ = checked(&fake, &NETWORK);
    assert_eq!(
        fake.calls(),
        [("NETWORK", "network:2001:db8:1::/48".to_owned())]
    );
}

#[test]
fn the_key_text_is_the_network_key() {
    let network = NetworkKey::from_address(Some("203.0.113.7"));
    assert_eq!(Key::Network(&network).as_str(), network.as_str());
    assert_eq!(Key::Network(&network).as_str(), "network:203.0.113.7");
}
