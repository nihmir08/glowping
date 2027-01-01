//! Names and addresses, asked from the system. Looking up names blocks and belongs on a thread of its own.

use std::net::IpAddr;

pub use crate::system::{name_of, path_to, resolve};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    pub ip: IpAddr,
    /// Network interface for link-local IPv6 addresses, otherwise 0.
    pub scope: u32,
}

/// How this computer gets to a target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Path {
    pub own: Option<IpAddr>,
    /// First station; `None` if the target is on the same network or behind a tunnel.
    pub gateway: Option<IpAddr>,
    pub interface: u32,
    /// The first step goes over Wi-Fi.
    pub wireless: bool,
    /// Everything goes through a tunnel first.
    pub vpn: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_addresses_need_no_lookup() {
        assert_eq!(
            resolve("127.0.0.1").unwrap(),
            [Address {
                ip: "127.0.0.1".parse().unwrap(),
                scope: 0
            }]
        );
        assert_eq!(
            resolve("::1").unwrap(),
            [Address {
                ip: "::1".parse().unwrap(),
                scope: 0
            }]
        );
    }

    #[test]
    fn this_computer_is_reached_without_a_gateway() {
        let here = Address {
            ip: "127.0.0.1".parse().unwrap(),
            scope: 0,
        };
        let path = path_to(here);
        assert_eq!((path.own, path.gateway), (Some(here.ip), None));
    }

    #[test]
    fn unknown_names_are_an_error() {
        assert!(resolve("does-not-exist.invalid").is_err());
    }
}
