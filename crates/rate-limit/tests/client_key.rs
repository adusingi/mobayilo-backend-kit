//! The client key: IPv4 as it is, IPv6 cut to /64, IPv4 inside IPv6 as
//! IPv4, and one shared key for a missing or invalid address.

use rate_limit::{ClientKey, Key, MAX_ADDRESS_BYTES, TokenKey};

fn key(address: &str) -> String {
    ClientKey::from_address(Some(address)).as_str().to_owned()
}

fn shared() -> String {
    ClientKey::from_address(None).as_str().to_owned()
}

#[test]
fn ipv4_is_kept_as_it_is() {
    assert_eq!(key("203.0.113.7"), "client:203.0.113.7");
    assert_ne!(key("203.0.113.7"), key("203.0.113.8"));
}

#[test]
fn ipv6_is_cut_to_its_64_prefix() {
    assert_eq!(
        key("2001:db8:1:2:aaaa:bbbb:cccc:dddd"),
        "client:2001:db8:1:2::/64"
    );
    assert_eq!(key("2001:db8:1:2::1"), key("2001:db8:1:2:ffff::9"));
    assert_ne!(key("2001:db8:1:2::1"), key("2001:db8:1:3::1"));
}

#[test]
fn ipv6_spellings_of_one_prefix_give_one_key() {
    assert_eq!(key("2001:DB8:1:2::1"), key("2001:0db8:0001:0002:0:0:0:1"));
}

#[test]
fn ipv4_inside_ipv6_is_ipv4() {
    assert_eq!(key("::ffff:203.0.113.7"), "client:203.0.113.7");
    assert_eq!(key("::ffff:cb00:7107"), "client:203.0.113.7");
}

#[test]
fn an_address_with_a_zone_is_invalid() {
    assert_eq!(key("fe80::1%eth0"), shared());
    assert_eq!(key("fe80::1%1"), shared());
}

#[test]
fn a_missing_or_empty_address_is_the_shared_key() {
    assert_eq!(shared(), "client:unknown");
    assert_eq!(key(""), shared());
}

#[test]
fn other_invalid_text_is_the_shared_key() {
    for text in [
        "unknown",
        " 203.0.113.7",
        "203.0.113.7 ",
        "203.0.113.7:443",
        "[2001:db8::1]",
        "203.000.113.7",
        "2001:db8::1/64",
        "203.0.113.7, 198.51.100.1",
    ] {
        assert_eq!(key(text), shared(), "{text:?}");
    }
}

#[test]
fn a_very_long_address_is_the_shared_key() {
    let longest = "0000:0000:0000:0000:0000:ffff:255.255.255.255";
    assert_eq!(longest.len(), MAX_ADDRESS_BYTES);
    assert_eq!(key(longest), "client:255.255.255.255");
    let padded = format!("0{longest}");
    assert_eq!(key(&padded), shared());
    assert_eq!(key(&"1".repeat(100_000)), shared());
}

#[test]
fn a_client_key_and_a_token_key_are_never_equal() {
    let client = ClientKey::from_address(Some("203.0.113.7"));
    for id in ["client:203.0.113.7", "203.0.113.7", "", "client:unknown"] {
        let token = TokenKey::new(id);
        assert_ne!(Key::Token(&token).as_str(), Key::Client(&client).as_str());
        let unknown = ClientKey::from_address(None);
        assert_ne!(Key::Token(&token).as_str(), Key::Client(&unknown).as_str());
    }
    assert_eq!(Key::Token(&TokenKey::new("tok_1")).as_str(), "token:tok_1");
}
