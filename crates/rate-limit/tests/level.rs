//! A level: a name, a limit above zero and a period the binding accepts.

use rate_limit::{Level, OnFailure, Period};

#[test]
fn a_level_keeps_its_settings() {
    const OUTER: Level = Level::new("OUTER", 300, Period::Sixty, OnFailure::Refuse);
    assert_eq!(OUTER.name(), "OUTER");
    assert_eq!(OUTER.limit(), 300);
    assert_eq!(OUTER.period(), Period::Sixty);
    assert_eq!(OUTER.on_failure(), OnFailure::Refuse);
}

#[test]
fn the_periods_are_the_ones_of_the_binding() {
    assert_eq!(Period::Ten.seconds(), 10);
    assert_eq!(Period::Sixty.seconds(), 60);
}

#[test]
#[should_panic(expected = "limit")]
fn a_limit_of_zero_is_refused() {
    let _ = Level::new("OUTER", 0, Period::Ten, OnFailure::Refuse);
}

#[test]
#[should_panic(expected = "name")]
fn an_empty_name_is_refused() {
    let _ = Level::new("", 1, Period::Ten, OnFailure::Refuse);
}
