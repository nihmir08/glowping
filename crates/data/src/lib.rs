//! Which network an address belongs to, and the history of measurements (`History`).
//!
//! The table is part of the program file. The system only loads the few pages of it that a lookup touches, so it costs
//! neither time at startup nor memory worth mentioning. `scripts/networks.mjs` creates it and describes its format.

mod entry;
#[cfg(feature = "history")]
mod history;
mod hubs;
mod places;
#[cfg(not(feature = "history"))]
mod without;

use std::net::IpAddr;

pub use entry::{Entry, Minute};
#[cfg(feature = "history")]
pub use history::History;
pub use hubs::place_in;
pub use places::{exchange_at, Places};
#[cfg(not(feature = "history"))]
pub use without::History;

static TABLE: &[u8] = include_bytes!("../assets/networks.bin");
const HEAD: usize = 28;
const BLOCK: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    /// Number of the network in the internet; 0 for exchanges, which do not have one of their own.
    pub asn: u32,
    /// The name people know, without legal form: "Vodafone", "GitHub".
    pub name: &'static str,
    /// Two letters, or empty.
    pub country: &'static str,
    /// A place where networks meet and hand over traffic.
    pub exchange: bool,
}

/// Exchanges use addresses that are not announced anywhere, so they are missing in the table.
/// Checked against the RIPE database on 2026-12-31: first address, length of the prefix, name, country.
const EXCHANGES_V4: [([u8; 4], u32, &str, &str); 16] = [
    ([37, 49, 236, 0], 22, "France-IX Paris", "FR"),
    ([80, 81, 192, 0], 21, "DE-CIX Frankfurt", "DE"),
    ([80, 249, 208, 0], 22, "AMS-IX Amsterdam", "NL"),
    ([91, 206, 52, 0], 23, "SwissIX", "CH"),
    ([185, 1, 192, 0], 23, "DE-CIX Madrid", "ES"),
    ([185, 1, 208, 0], 23, "DE-CIX München", "DE"),
    ([185, 1, 210, 0], 23, "DE-CIX Hamburg", "DE"),
    ([193, 149, 0, 0], 23, "ESPANIX", "ES"),
    ([193, 178, 185, 0], 24, "BCIX Berlin", "DE"),
    ([193, 203, 0, 0], 23, "VIX Wien", "AT"),
    ([193, 239, 116, 0], 22, "NL-ix", "NL"),
    ([194, 9, 117, 0], 24, "MegaIX Berlin", "DE"),
    ([194, 42, 48, 0], 24, "Equinix Zürich", "CH"),
    ([194, 68, 123, 0], 24, "Netnod Stockholm", "SE"),
    ([195, 66, 224, 0], 21, "LINX London", "GB"),
    ([217, 29, 64, 0], 21, "MIX Milano", "IT"),
];
/// The third group of 2001:7f8:x::/48; the whole of 2001:7f8::/32 is reserved for exchanges.
const EXCHANGES_V6: [(u16, &str, &str); 9] = [
    (0x00, "DE-CIX Frankfurt", "DE"),
    (0x01, "AMS-IX Amsterdam", "NL"),
    (0x04, "LINX London", "GB"),
    (0x0d, "Netnod Stockholm", "SE"),
    (0x13, "NL-ix", "NL"),
    (0x24, "SwissIX", "CH"),
    (0x30, "VIX Wien", "AT"),
    (0x44, "DE-CIX München", "DE"),
    (0x54, "France-IX", "FR"),
];

/// The network of an address. `None` for private addresses and those that belong to nobody.
pub fn network_of(ip: IpAddr) -> Option<Network> {
    let exchange = |name, country| {
        Some(Network {
            asn: 0,
            name,
            country,
            exchange: true,
        })
    };
    match ip {
        IpAddr::V4(ip) => {
            let value = u32::from(ip);
            let met = EXCHANGES_V4.iter().find(|(first, length, ..)| (value ^ u32::from_be_bytes(*first)) >> (32 - length) == 0);
            met.map_or_else(|| Table::get().find(false, u64::from(value)), |(_, _, name, country)| exchange(name, country))
        }
        IpAddr::V6(ip) => {
            let groups = ip.segments();
            if groups[..2] == [0x2001, 0x7f8] {
                let (name, country) = EXCHANGES_V6
                    .iter()
                    .find(|(third, ..)| *third == groups[2])
                    .map_or(("", ""), |(_, name, country)| (*name, *country));
                return exchange(name, country);
            }
            Table::get().find(true, (u128::from(ip) >> 64) as u64)
        }
    }
}

struct Table {
    index: [&'static [u8]; 2],
    entries: [&'static [u8]; 2],
    networks: &'static [u8],
    names: &'static [u8],
}

fn number(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

impl Table {
    fn get() -> Self {
        let size = |n: usize| number(TABLE, 4 + 4 * n);
        let mut rest = &TABLE[HEAD..];
        let mut take = |length: usize| {
            let (part, after) = rest.split_at(length);
            rest = after;
            part
        };
        let index = [take(size(0) * 8), take(size(1) * 12)];
        let entries = [take(size(2)), take(size(3))];
        Self {
            index,
            entries,
            networks: take(size(4) * 8),
            names: take(size(5)),
        }
    }

    fn find(&self, v6: bool, address: u64) -> Option<Network> {
        let (index, entries) = (self.index[usize::from(v6)], self.entries[usize::from(v6)]);
        let width = if v6 { 12 } else { 8 };
        let first = |block: usize| {
            let at = &index[block * width..];
            if v6 {
                u64::from_le_bytes([at[0], at[1], at[2], at[3], at[4], at[5], at[6], at[7]])
            } else {
                number(at, 0) as u64
            }
        };
        // The last block that begins at or before the address.
        let (mut low, mut high) = (0, index.len() / width);
        while low < high {
            let middle = usize::midpoint(low, high);
            if first(middle) <= address {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        let block = low.checked_sub(1)?;

        let mut at = number(index, block * width + width - 4);
        let mut start = first(block);
        let mut network = 0;
        for _ in 0..BLOCK {
            if at >= entries.len() {
                break;
            }
            start += varint(entries, &mut at);
            let here = varint(entries, &mut at);
            if start > address {
                break;
            }
            network = here as usize;
        }
        (network != 0).then(|| self.network(network))
    }

    fn network(&self, id: usize) -> Network {
        let from = number(self.networks, id * 8 + 4);
        let to = if (id + 1) * 8 < self.networks.len() {
            number(self.networks, (id + 1) * 8 + 4)
        } else {
            self.names.len()
        };
        let text = std::str::from_utf8(&self.names[from..to]).unwrap_or_default();
        let (country, name) = text.split_at_checked(2).unwrap_or_default();
        Network {
            asn: number(self.networks, id * 8) as u32,
            name,
            country: country.trim(),
            exchange: false,
        }
    }
}

fn varint(bytes: &[u8], at: &mut usize) -> u64 {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let byte = bytes[*at];
        *at += 1;
        value |= u64::from(byte & 127) << shift;
        if byte < 128 {
            break;
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(ip: &str) -> Option<&'static str> {
        network_of(ip.parse().unwrap()).map(|network| network.name)
    }

    #[test]
    fn knows_well_known_addresses() {
        for (ip, want) in [
            ("1.1.1.1", "Cloudflare"),
            ("8.8.8.8", "Google"),
            ("9.9.9.9", "Quad9"),
            ("140.82.121.4", "GitHub"),
            ("193.99.144.80", "Plus.line"),
            ("80.81.196.80", "DE-CIX Frankfurt"),
            ("80.81.199.255", "DE-CIX Frankfurt"),
            ("2606:4700:4700::1111", "Cloudflare"),
            ("2001:4860:4860::8888", "Google"),
            ("2001:7f8::1a27:5051:c09d", "DE-CIX Frankfurt"),
        ] {
            assert_eq!(name(ip), Some(want), "{ip}");
        }
        assert_eq!(
            network_of("1.1.1.1".parse().unwrap()),
            Some(Network {
                asn: 13335,
                name: "Cloudflare",
                country: "US",
                exchange: false
            })
        );
        assert!(network_of("2001:7f8:ffff::1".parse().unwrap()).unwrap().exchange, "an exchange without a known name");
    }

    #[test]
    fn private_and_unused_addresses_belong_to_nobody() {
        for ip in [
            "0.0.0.0",
            "10.0.0.1",
            "127.0.0.1",
            "192.168.178.1",
            "172.16.0.1",
            "255.255.255.255",
            "::1",
            "fe80::1",
            "fd00::1",
            "ffff:ffff:ffff:ffff::1",
        ] {
            assert_eq!(name(ip), None, "{ip}");
        }
    }

    #[test]
    fn every_network_can_be_read() {
        let table = Table::get();
        let count = table.networks.len() / 8;
        assert!(count > 80_000, "{count}");
        for id in 1..count {
            let network = table.network(id);
            assert!(network.asn > 0 && !network.name.is_empty(), "{network:?}");
        }
    }
}
