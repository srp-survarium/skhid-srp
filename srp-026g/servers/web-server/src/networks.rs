//! What the admin pages write beside an address: its country, and the
//! known VPN or hosting network it is in.
//!
//! - The networks of `networks/known.tsv`, their address ranges in
//!   `networks/ranges.tsv` (made by `networks/build` from iptoasn.com's
//!   public-domain table), built in. An address of no listed network (a
//!   home or mobile one) has no mark.
//! - The country of every range in `networks/countries.tsv`, made by
//!   `networks/build countries` from DB-IP's IP to Country Lite (CC BY 4.0,
//!   credited on the pages: [`CREDIT`]); too big to commit, it is read at
//!   the first lookup from `SRP_COUNTRIES` (the image's own, made when it is
//!   built), else this crate's folder. Without it no country is shown.
//!
//! Offline: the lookups read only these files; no address is sent anywhere.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::OnceLock;

const KNOWN: &str = include_str!("../networks/known.tsv");
const RANGES: &str = include_str!("../networks/ranges.tsv");
const COUNTRY_NAMES: &str = include_str!("../networks/country-names.tsv");

/// The countries' source, as its licence asks it to be credited.
pub(crate) const CREDIT: &str =
    "<p class=empty><small>Countries: <a href=\"https://db-ip.com\">IP geolocation by DB-IP</a> (CC BY 4.0).</small></p>";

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

/// `ip` with its country and network as the page's HTML: `1.2.3.4 UA`, or
/// `1.2.3.4<br><small>VPN: …, exit in NL</small>`.
pub(crate) fn address_html(ip: IpAddr) -> String {
    format!("{ip}{}", mark_html(ip))
}

/// What the page writes after `ip` (in a cell kept to one line): its
/// country, ` UA`; for a VPN or hosting network, under it,
/// `<br><small>VPN: …, exit in NL</small>` (the exit's country, not the
/// player's); or nothing.
pub(crate) fn mark_html(ip: IpAddr) -> String {
    mark_of(of(ip), country(ip))
}

fn mark_of(network: Option<&Network>, country: Option<Country>) -> String {
    let exit = ": the exit's country, not the player's";
    match (network, country) {
        (Some(network), Some(country)) => format!(
            "<br><small>{}, exit in {}</small>",
            crate::escape(&network.to_string()),
            country_html(country, exit)
        ),
        (Some(network), None) => format!("<br><small>{}</small>", crate::escape(&network.to_string())),
        (None, Some(country)) => format!(" <small>{}</small>", country_html(country, "")),
        (None, None) => String::new(),
    }
}

/// A country, as the table writes it: two capital letters (ISO 3166-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Country([u8; 2]);

impl Country {
    /// The table's code; `ZZ` (no country) is none.
    fn parse(code: &str) -> Option<Self> {
        match code.as_bytes() {
            &[a, b] if a.is_ascii_uppercase() && b.is_ascii_uppercase() && code != "ZZ" => Some(Self([a, b])),
            _ => None,
        }
    }

    /// Its English name, if the names table has it.
    fn name(self) -> Option<&'static str> {
        static NAMES: OnceLock<HashMap<[u8; 2], &'static str>> = OnceLock::new();
        NAMES
            .get_or_init(|| {
                COUNTRY_NAMES
                    .lines()
                    .filter(|line| !line.starts_with('#'))
                    .filter_map(|line| {
                        let (code, name) = line.split_once('\t')?;
                        Some((Country::parse(code)?.0, name))
                    })
                    .collect()
            })
            .get(&self.0)
            .copied()
    }
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", char::from(self.0[0]), char::from(self.0[1]))
    }
}

/// Each range's first address and its country, apart per family: a range
/// ends where the next starts.
#[derive(Default)]
struct Countries {
    v4: (Vec<u32>, Vec<Option<Country>>),
    v6: (Vec<u128>, Vec<Option<Country>>),
}

impl Countries {
    fn parse(text: &str) -> Result<Self, String> {
        let mut table = Self::default();
        for line in text.lines().filter(|line| !line.starts_with('#') && !line.is_empty()) {
            let (start, code) = line.split_once('\t').ok_or_else(|| format!("row {line:?}"))?;
            let country = Country::parse(code);
            match start.parse::<IpAddr>().map_err(|_| format!("row {line:?}"))? {
                IpAddr::V4(v4) => {
                    table.v4.0.push(u32::from(v4));
                    table.v4.1.push(country);
                }
                IpAddr::V6(v6) => {
                    table.v6.0.push(u128::from(v6));
                    table.v6.1.push(country);
                }
            }
        }
        if !table.v4.0.is_sorted() || !table.v6.0.is_sorted() {
            return Err("its ranges are out of order".to_owned());
        }
        Ok(table)
    }

    /// The country of the range `ip` is in.
    fn of(&self, ip: IpAddr) -> Option<Country> {
        fn find<T: Ord + Copy>((starts, countries): &(Vec<T>, Vec<Option<Country>>), at: T) -> Option<Country> {
            let after = starts.partition_point(|start| *start <= at);
            *countries.get(after.checked_sub(1)?)?
        }
        match ip.to_canonical() {
            IpAddr::V4(v4) => find(&self.v4, u32::from(v4)),
            IpAddr::V6(v6) => find(&self.v6, u128::from(v6)),
        }
    }
}

/// The country table, read once (see the module's notes).
fn countries() -> &'static Countries {
    static COUNTRIES: OnceLock<Countries> = OnceLock::new();
    COUNTRIES.get_or_init(|| {
        let path = std::env::var("SRP_COUNTRIES")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/networks/countries.tsv").to_owned());
        let read = std::fs::read_to_string(&path).map_err(|error| error.to_string());
        match read.and_then(|text| Countries::parse(&text)) {
            Ok(table) => table,
            Err(error) => {
                log::error!("No countries on the admin pages: {path}: {error} (networks/build countries makes it)");
                Countries::default()
            }
        }
    })
}

/// The country `ip` is in, if the table knows it.
pub(crate) fn country(ip: IpAddr) -> Option<Country> {
    countries().of(ip)
}

/// The network of `ip` as a log line's note, with its country: ` [UA]`,
/// ` [VPN: …, exit in NL]` (the exit's country, not the player's), or
/// nothing.
pub(crate) fn note(ip: IpAddr) -> String {
    note_of(of(ip), country(ip))
}

fn note_of(network: Option<&Network>, country: Option<Country>) -> String {
    match (network, country) {
        (Some(network), Some(country)) => format!(" [{network}, exit in {country}]"),
        (Some(network), None) => format!(" [{network}]"),
        (None, Some(country)) => format!(" [{country}]"),
        (None, None) => String::new(),
    }
}

/// A country as the page's HTML: its code, its name on hover (`why` after it).
fn country_html(country: Country, why: &str) -> String {
    let name = country.name().unwrap_or("a country the names table lacks");
    format!("<abbr title=\"{}{why}\">{country}</abbr>", crate::escape(name))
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
    }

    #[test]
    fn a_country_is_its_ranges_and_a_vpns_is_its_exits() {
        let table = Countries::parse("# a header\n0.0.0.0\tZZ\n5.0.0.0\tUA\n6.0.0.0\tPL\n::\tZZ\n2a00::\tNL\n").unwrap();
        let find = |text: &str| table.of(text.parse().unwrap());
        let (ua, pl, nl) = (Country::parse("UA"), Country::parse("PL"), Country::parse("NL"));
        assert_eq!(find("4.255.255.255"), None);
        assert_eq!(find("5.1.2.3"), ua);
        assert_eq!(find("::ffff:6.0.0.1"), pl);
        assert_eq!(find("2a00:1::1"), nl);
        assert!(Countries::parse("5.0.0.0\tUA\n1.0.0.0\tPL\n").is_err());
        assert!(Country::parse("ZZ").is_none() && Country::parse("ua").is_none());
        assert_eq!(ua.and_then(Country::name), Some("Ukraine"));

        let warp = of("1.1.1.1".parse().unwrap());
        assert_eq!(note_of(warp, nl), " [VPN: Cloudflare WARP, exit in NL]");
        assert_eq!(note_of(None, ua), " [UA]");
        assert_eq!(note_of(None, None), "");
        assert_eq!(mark_of(None, ua), " <small><abbr title=\"Ukraine\">UA</abbr></small>");
        assert_eq!(
            mark_of(warp, nl),
            "<br><small>VPN: Cloudflare WARP, exit in <abbr title=\"Netherlands: the exit's country, not the player's\">NL</abbr></small>"
        );
    }
}
