//! The network key: an IPv6 address cut to its /48, an IPv4 address (also
//! one inside IPv6) as it is, and one shared key for a missing or invalid
//! address. A network key is never equal to a client key.

use rate_limit::{ClientKey, MAX_ADDRESS_BYTES, NetworkKey};

fn network(address: &str) -> String {
    NetworkKey::from_address(Some(address)).as_str().to_owned()
}

fn shared() -> String {
    NetworkKey::from_address(None).as_str().to_owned()
}

#[test]
fn ipv6_is_cut_to_its_48_prefix() {
    assert_eq!(
        network("2001:db8:1:2:aaaa:bbbb:cccc:dddd"),
        "network:2001:db8:1::/48"
    );
    // Two /64 of one /48 share the network; another /48 does not.
    assert_eq!(network("2001:db8:1:2::1"), network("2001:db8:1:ffff::9"));
    assert_ne!(network("2001:db8:1:2::1"), network("2001:db8:2:2::1"));
    assert_eq!(
        network("2001:DB8:1::1"),
        network("2001:0db8:0001:0000::0001")
    );
}

#[test]
fn ipv4_stays_whole_also_inside_ipv6() {
    assert_eq!(network("203.0.113.7"), "network:203.0.113.7");
    assert_ne!(network("203.0.113.7"), network("203.0.113.8"));
    assert_eq!(network("::ffff:203.0.113.7"), "network:203.0.113.7");
    assert_eq!(network("::ffff:cb00:7107"), "network:203.0.113.7");
}

#[test]
fn an_unknown_address_is_the_one_shared_network() {
    assert_eq!(shared(), "network:unknown");
    let longest = "0000:0000:0000:0000:0000:ffff:255.255.255.255";
    assert_eq!(longest.len(), MAX_ADDRESS_BYTES);
    for text in [
        "",
        "unknown",
        "fe80::1%eth0",
        " 203.0.113.7",
        "203.0.113.7:443",
        "2001:db8::/48",
        &format!("0{longest}"),
    ] {
        assert_eq!(network(text), shared(), "{text:?}");
    }
}

#[test]
fn a_network_key_is_never_a_client_key() {
    for address in [
        None,
        Some("203.0.113.7"),
        Some("::ffff:203.0.113.7"),
        Some("2001:db8:1::"),
        Some("2001:db8:1:2::1"),
        Some("invalid"),
    ] {
        let client = ClientKey::from_address(address);
        let network = NetworkKey::from_address(address);
        assert_ne!(network.as_str(), client.as_str(), "{address:?}");
        assert!(network.as_str().starts_with("network:"));
    }
}
