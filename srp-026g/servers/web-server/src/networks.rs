//! The known VPN or hosting network an address is in, for the admin pages
//! to mark beside it: the networks of `networks/known.tsv`, their address
//! ranges in `networks/ranges.tsv` (made by `networks/build` from
//! iptoasn.com's public-domain table). Offline: the lookup reads only these
//! files, built in; no address is sent anywhere. An address of no listed
//! network (a home or mobile one) has no mark.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::OnceLock;

const KNOWN: &str = include_str!("../networks/known.tsv");
const RANGES: &str = include_str!("../networks/ranges.tsv");

/// What a network is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Vpn,
    Hosting,
}

/// A listed network, as the page names it: `VPN: Mullvad`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Network {
    kind: Kind,
    name: &'static str,
}

impl fmt::Display for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            Kind::Vpn => write!(f, "VPN: {}", self.name),
            Kind::Hosting => write!(f, "hosting: {}", self.name),
        }
    }
}

/// The ranges, sorted and apart, each with its network.
struct Table {
    ranges: Vec<(u128, u128, usize)>,
    networks: Vec<Network>,
}

/// An address as one number: IPv4 as its IPv4-mapped IPv6 address.
fn key(ip: IpAddr) -> u128 {
    match ip.to_canonical() {
        IpAddr::V4(v4) => u128::from(v4.to_ipv6_mapped()),
        IpAddr::V6(v6) => u128::from(v6),
    }
}

/// The built-in files, read once. They are the repository's: a malformed
/// row is a fault of the build, not of anything a player sent.
fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let rows = |text: &'static str| {
            text.lines()
                .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
                .map(|line| line.split('\t').collect::<Vec<_>>())
        };
        let mut networks = Vec::new();
        let mut by_as = HashMap::new();
        for row in rows(KNOWN) {
            let kind = match row.get(1) {
                Some(&"vpn") => Kind::Vpn,
                Some(&"hosting") => Kind::Hosting,
                kind => panic!("networks/known.tsv: kind {kind:?} is neither vpn nor hosting"),
            };
            let name = row.get(2).map(|name| name.trim()).filter(|name| !name.is_empty());
            let (Ok(number), Some(name)) = (row[0].parse::<u32>(), name) else {
                panic!("networks/known.tsv: row {row:?}");
            };
            by_as.insert(number, networks.len());
            networks.push(Network { kind, name });
        }
        let mut ranges: Vec<(u128, u128, usize)> = rows(RANGES)
            .map(|row| {
                let parsed = (row.first().and_then(|start| start.parse::<IpAddr>().ok()))
                    .zip(row.get(1).and_then(|end| end.parse::<IpAddr>().ok()))
                    .zip(row.get(2).and_then(|number| by_as.get(&number.parse::<u32>().ok()?)));
                let Some(((start, end), &network)) = parsed else {
                    panic!("networks/ranges.tsv: row {row:?} (made from another known.tsv? run networks/build)");
                };
                (key(start), key(end), network)
            })
            .collect();
        ranges.sort_unstable();
        Table { ranges, networks }
    })
}

/// The listed network `ip` is in, if any.
pub(crate) fn of(ip: IpAddr) -> Option<&'static Network> {
    let table = table();
    let ip = key(ip);
    let after = table.ranges.partition_point(|range| range.0 <= ip);
    let &(_, end, network) = table.ranges.get(after.checked_sub(1)?)?;
    (ip <= end).then(|| &table.networks[network])
}

/// `ip` and its network as the page's HTML: `1.2.3.4<br><small>VPN: …</small>`.
pub(crate) fn address_html(ip: IpAddr) -> String {
    format!("{ip}{}", mark_html(ip))
}

/// The network of `ip` as the page's HTML, under the address in a cell
/// kept to one line: `<br><small>VPN: …</small>`, or nothing.
pub(crate) fn mark_html(ip: IpAddr) -> String {
    of(ip).map_or_else(String::new, |network| {
        format!("<br><small>{}</small>", crate::escape(&network.to_string()))
    })
}

/// The network of `ip` as a log line's note: ` [VPN: …]`, or nothing.
pub(crate) fn note(ip: IpAddr) -> String {
    of(ip).map_or_else(String::new, |network| format!(" [{network}]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ranges_are_apart_and_each_of_a_listed_network() {
        let table = table();
        assert!(table.ranges.len() > 1000, "{} ranges", table.ranges.len());
        for pair in table.ranges.windows(2) {
            assert!(pair[0].0 <= pair[0].1 && pair[0].1 < pair[1].0, "{pair:?}");
        }
    }

    #[test]
    fn a_listed_network_is_marked_and_another_is_not() {
        let at = |text: &str| of(text.parse().unwrap()).map(ToString::to_string);
        assert_eq!(at("1.1.1.1").as_deref(), Some("VPN: Cloudflare WARP"));
        assert_eq!(at("::ffff:1.1.1.1").as_deref(), Some("VPN: Cloudflare WARP"));
        // Documentation and private addresses are no listed network's.
        for none in ["192.0.2.1", "10.0.0.1", "127.0.0.1", "2001:db8::1", "0.0.0.0", "255.255.255.255"] {
            assert_eq!(at(none), None, "{none}");
        }
        assert_eq!(address_html("192.0.2.1".parse().unwrap()), "192.0.2.1");
        assert_eq!(note("1.1.1.1".parse().unwrap()), " [VPN: Cloudflare WARP]");
    }
}
