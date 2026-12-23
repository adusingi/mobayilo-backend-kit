//! The keys that a counter receives: the client of a request, from the
//! address that the host trusts, and a token that the host found; and the
//! network of the client, for a limit of a whole network.

use std::net::{IpAddr, Ipv6Addr};

/// The longest address text that is read:
/// `0000:0000:0000:0000:0000:ffff:255.255.255.255` (45 bytes). A longer
/// text is not parsed and gives the shared key.
pub const MAX_ADDRESS_BYTES: usize = 45;

/// The prefix of every client key.
const CLIENT_PREFIX: &str = "client:";
/// The prefix of every token key. It differs from [`CLIENT_PREFIX`], so a
/// client key and a token key are never equal.
const TOKEN_PREFIX: &str = "token:";
/// The key of every request without a valid address.
const SHARED_CLIENT: &str = "client:unknown";
/// The prefix of every network key. It differs from [`CLIENT_PREFIX`], so a
/// client key and a network key are never equal.
const NETWORK_PREFIX: &str = "network:";
/// The network key of every request without a valid address.
const SHARED_NETWORK: &str = "network:unknown";

/// The client of a request, as a counter key.
///
/// - IPv4: the address, for example `client:203.0.113.7`.
/// - IPv6: its /64, for example `client:2001:db8:1:2::/64`, because one
///   home or phone network usually has a whole /64.
/// - IPv4 inside IPv6 (`::ffff:203.0.113.7`): the IPv4 address.
/// - A missing or invalid address, also one with a zone (`fe80::1%eth0`),
///   spaces or a port: the one shared key `client:unknown`. All such
///   requests then share one counter, which is stricter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientKey(String);

impl ClientKey {
    /// The key for `address`: the text of the header that the host trusts,
    /// for example `CF-Connecting-IP` on Cloudflare, or `None` without it.
    #[must_use]
    pub fn from_address(address: Option<&str>) -> Self {
        let text = match parse(address) {
            None => SHARED_CLIENT.to_owned(),
            Some(IpAddr::V4(v4)) => format!("{CLIENT_PREFIX}{v4}"),
            Some(IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
                Some(v4) => format!("{CLIENT_PREFIX}{v4}"),
                None => format!("{CLIENT_PREFIX}{}/64", prefix(v6, 64)),
            },
        };
        Self(text)
    }

    /// The key text, with its `client:` prefix. A host may also use it as
    /// the client identifier of other limits (for example the send limits
    /// of `passwordless-auth`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The network of a client, as a key for a limit of a whole network (for
/// example the network limit of the send limits of `passwordless-auth`).
///
/// - IPv6: its /48, for example `network:2001:db8:1::/48`, because one
///   customer of a provider often has a whole /48, so it has 65 536 /64
///   client keys.
/// - IPv4, also inside IPv6 (`::ffff:203.0.113.7`): the whole address,
///   for example `network:203.0.113.7`. A cut of IPv4 would put the
///   customers of other providers together.
/// - A missing or invalid address, by the rule of [`ClientKey`]: the one
///   shared key `network:unknown`.
///
/// The text starts with `network:`, so it is never equal to the text of a
/// [`ClientKey`], also for one IPv4 address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkKey(String);

impl NetworkKey {
    /// The network key for `address`: the same text as for
    /// [`ClientKey::from_address`].
    #[must_use]
    pub fn from_address(address: Option<&str>) -> Self {
        let text = match parse(address) {
            None => SHARED_NETWORK.to_owned(),
            Some(IpAddr::V4(v4)) => format!("{NETWORK_PREFIX}{v4}"),
            Some(IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
                Some(v4) => format!("{NETWORK_PREFIX}{v4}"),
                None => format!("{NETWORK_PREFIX}{}/48", prefix(v6, 48)),
            },
        };
        Self(text)
    }

    /// The key text, with its `network:` prefix.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The address of `address`, when it is a valid address of at most
/// [`MAX_ADDRESS_BYTES`] without a zone.
fn parse(address: Option<&str>) -> Option<IpAddr> {
    address
        .filter(|text| text.len() <= MAX_ADDRESS_BYTES)
        .and_then(|text| text.parse::<IpAddr>().ok())
}

/// `address` with all bits after its first `bits` set to zero
/// (`bits` is 48 or 64).
fn prefix(address: Ipv6Addr, bits: u32) -> Ipv6Addr {
    Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << (128 - bits)))
}

/// A token that the host found, as a counter key: `token:<id>`.
///
/// No `Debug`: the id is the host's choice, and it must never be the
/// token secret.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenKey(String);

impl TokenKey {
    /// The key for the token with the stable id `id`: the id of its
    /// database row, or a digest of the token. Never the token secret
    /// itself, because the counter (and its logs) receive the key.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self(format!("{TOKEN_PREFIX}{id}"))
    }
}

/// The key that a [`Counter`](crate::Counter) counts.
#[derive(Clone, Copy)]
pub enum Key<'a> {
    /// The client of the request.
    Client(&'a ClientKey),
    /// A token that the host found.
    Token(&'a TokenKey),
    /// The network of the client, for a limit of a whole network.
    Network(&'a NetworkKey),
}

impl Key<'_> {
    /// The key text. A client key starts with `client:`, a token key with
    /// `token:` and a network key with `network:`, so no two kinds share a
    /// counter.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Client(client) => &client.0,
            Self::Token(token) => &token.0,
            Self::Network(network) => &network.0,
        }
    }
}
